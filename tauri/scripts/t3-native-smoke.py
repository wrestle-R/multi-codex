"""Download and verify official T3, then boot two credential-free desktop fixtures."""
import errno, hashlib, json, os, pathlib, platform, plistlib, signal, subprocess, sys, tempfile, time, urllib.request, urllib.error, shutil
root = pathlib.Path(__file__).resolve().parents[2]
account_import = sys.argv[1:] == ['--account-import']
version = '0.1.15' if account_import else '0.1.7'
windows = platform.system() == 'Windows'
macos = platform.system() == 'Darwin'
if windows and account_import:
    asset = f't3-{version}-win32-x64.zip'
elif windows:
    asset = f'T3-Code-{version}-x64.exe'
elif macos:
    architecture = "arm64" if platform.machine() == "arm64" else "x64"
    asset = f'T3-Code-{version}-{architecture}.zip'
else:
    asset = f'T3-Code-{version}-amd64.deb'
base = f'https://github.com/pingdotgg/t3code/releases/download/v{version}/'
# Pin the continuation fixtures to GitHub's published asset digests. This avoids a
# shared unauthenticated API rate limit when the runner matrix starts together.
continuation_assets = {
    't3-0.1.15-win32-x64.zip': ('f385c865f277f9d6af8f97f5aa834b651d8b7e664226958f56d04e86bb5c3cab', 848500749),
    'T3-Code-0.1.15-arm64.zip': ('83b4e65eb974471d5464f403319ec44b768eaa4943cdfd778e8c90b8c1cceaa9', 848500781),
    'T3-Code-0.1.15-x64.zip': ('50dff9b51bcdeb7349048ba7ca0da7b85570d9bc411039a29ba96829281f9810', 848500753),
    'T3-Code-0.1.15-amd64.deb': ('d6c5b12b98dc79f6a57edf49f414c7d15167102da287bc256a0bf083e016bd85', 848500754),
}
class DesktopFixture(tempfile.TemporaryDirectory):
    def cleanup(self):
        # Chromium can finish an asynchronous write just after its process exits.
        deadline = time.monotonic() + 15
        while True:
            try:
                super().cleanup()
                return
            except OSError as error:
                if error.errno not in (errno.ENOTEMPTY, errno.EBUSY, errno.EACCES) or time.monotonic() >= deadline:
                    raise
                time.sleep(0.25)

with DesktopFixture(prefix='multi-codex-t3-') as directory:
    work = pathlib.Path(directory)
    archive = work / asset
    if account_import:
        expected, asset_id = continuation_assets[asset]
        fallback_url = f'https://api.github.com/repos/pingdotgg/t3code/releases/assets/{asset_id}'
    else:
        request = urllib.request.Request(f'https://api.github.com/repos/pingdotgg/t3code/releases/tags/v{version}', headers={'Accept':'application/vnd.github+json','User-Agent':'multi-codex-native-validation'})
        release = json.load(urllib.request.urlopen(request, timeout=60))
        upstream = next(item for item in release['assets'] if item['name'] == asset)
        expected = upstream['digest'].removeprefix('sha256:')
        fallback_url = upstream['url']
    # The normal release URL can time out while GitHub's public asset API works.
    # Both routes fetch the same pinned asset; digest verification remains mandatory.
    for attempt in range(4):
        url = base + asset if attempt % 2 == 0 else fallback_url
        download = urllib.request.Request(url, headers={'Accept':'application/octet-stream','User-Agent':'multi-codex-native-validation'})
        try:
            with urllib.request.urlopen(download, timeout=120) as response, archive.open('wb') as output:
                shutil.copyfileobj(response, output)
            break
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            archive.unlink(missing_ok=True)
            if attempt == 3:
                raise
            time.sleep(attempt + 1)
    assert len(expected) == 64, 'Official desktop asset digest is required'
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert digest == expected, 'Upstream T3 checksum mismatch'
    extracted = work / 'app'
    if windows and account_import:
        subprocess.run([sys.executable, '-m', 'zipfile', '-e', str(archive), str(extracted)], check=True)
        binary = next(extracted.rglob('t3.exe'))
    elif windows:
        # The unsuffixed x64 ZIP is a macOS bundle. Extract the Windows NSIS payload.
        installer = work / 'installer'
        subprocess.run(['7z', 'x', str(archive), f'-o{installer}', '-y'], check=True, stdout=subprocess.DEVNULL)
        payload = next(installer.rglob('app-64.7z'))
        subprocess.run(['7z', 'x', str(payload), f'-o{extracted}', '-y'], check=True, stdout=subprocess.DEVNULL)
        binary = next(p for p in extracted.rglob('*.exe') if 't3' in p.name.lower() and (p.parent/'resources/app.asar').is_file())
    elif macos:
        subprocess.run(['ditto', '-xk', str(archive), str(extracted)], check=True)
        bundle = next(extracted.glob('*.app'))
        with (bundle / 'Contents/Info.plist').open('rb') as info:
            binary = bundle / 'Contents/MacOS' / plistlib.load(info)['CFBundleExecutable']
    else:
        subprocess.run(['dpkg-deb', '-x', str(archive), str(extracted)], check=True)
        binary = next(p for p in extracted.rglob('t3code') if p.is_file() and os.access(p, os.X_OK) and p.stat().st_size > 1000000)
    command = ['cargo', 'run', '--locked', '--manifest-path', str(root/'cli/Cargo.toml'), '-p', 'multi-codex-core', '--example', 't3-launch-probe', '--', str(binary), str(work/'profiles')]
    # The third-party desktop fixture must never inherit CI signing or access tokens.
    fixture_env = {key:value for key,value in os.environ.items() if key not in {'TAURI_SIGNING_PRIVATE_KEY','TAURI_SIGNING_PRIVATE_KEY_PASSWORD','GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN'}}
    if account_import:
        fixture_env['MULTI_CODEX_TEST_T3'] = str(binary)
        if not windows:
            resources = binary.parent.parent / 'Resources' if macos else binary.parent / 'resources'
            fixture_env['MULTI_CODEX_TEST_T3_ENTRY'] = str(resources / 'app.asar/apps/server/dist/bin.mjs')
        subprocess.run(
            ['node', str(root / 'extension/scripts/t3-account-import-acceptance.mjs')],
            cwd=root, env=fixture_env, check=True, timeout=240,
        )
        sys.exit(0)
    probe = subprocess.Popen(command, cwd=root, env=fixture_env, start_new_session=not windows)
    try:
        assert probe.wait(timeout=240) == 0, 'T3 native account-isolation smoke failed'
    finally:
        if not windows:
            try:
                os.killpg(probe.pid, signal.SIGTERM)
                time.sleep(0.25)
                os.killpg(probe.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        elif probe.poll() is None:
            subprocess.run(['taskkill', '/F', '/T', '/PID', str(probe.pid)], capture_output=True)
    print(json.dumps({'upstreamVersion':version, 'asset':asset, 'sha256':digest, 'accounts':2, 'status':'passed', 'scope':'Disposable desktop startup and singleton isolation, no authenticated agent turn'}))
