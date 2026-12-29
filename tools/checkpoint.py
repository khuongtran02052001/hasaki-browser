"""Create a source snapshot with logs. Runs with Python >=3.11, Git is optional.
No output directory, runtime, provider CRX or real profile belongs under source.
"""
import argparse, datetime, hashlib, pathlib, subprocess, tempfile, tomllib, zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
VERSION=tomllib.loads((ROOT/'Cargo.toml').read_text(encoding='utf8'))['package']['version']
def files():
    for name in ['.gitignore','.cargo/config.toml','Cargo.toml','Cargo.lock','LICENSE','build.rs','README.md','HANDOVER.md','WORKLOG.md','demo.csv']:
        yield ROOT/name
    for sub in ['Casks','assets','docs','examples','extension','licenses','logs','src','tests','tools','vendor']:
        for f in sorted((ROOT/sub).rglob('*')):
            if not f.is_file() or f.is_symlink() or '__pycache__' in f.parts:continue
            if f.suffix.lower() in ['.env','.crx','.dpapi','.csv','.zip','.exe','.dll','.sqlite','.db','.pem','.pfx','.key','.pyc']:continue
            if f.name.startswith('.') or not f.resolve().is_relative_to(ROOT):continue
            yield f
def write(path,entries,prefix='',*,checksums=True):
    if path.exists():raise FileExistsError(f'Refusing to overwrite {path}')
    path.parent.mkdir(exist_ok=True,parents=True)
    hashes=[]
    with zipfile.ZipFile(path,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=7) as z:
        for name,f in entries:
            data=f.read_bytes()
            z.writestr(prefix+name,data)
            hashes.append(hashlib.sha256(data).hexdigest()+'  '+name+'\n')
        if checksums:
            z.writestr(prefix+'SHA256SUMS.txt',''.join(hashes))
    with zipfile.ZipFile(path) as z:
        assert z.testzip() is None
        assert len(z.namelist())==len(set(z.namelist()))
        if checksums:
            assert z.read(prefix+'SHA256SUMS.txt').decode() == ''.join(hashes)
        else:
            assert z.namelist() == ['gio.exe']
        for row in hashes:
            digest,name=row.rstrip('\n').split('  ',1)
            assert hashlib.sha256(z.read(prefix+name)).hexdigest()==digest,name
    print('OK',path.name,len(hashes),'files',path.stat().st_size,'bytes',hashlib.sha256(path.read_bytes()).hexdigest())
def snapshot(path,bundle):
    with tempfile.TemporaryDirectory() as tmp:
        entries=[(f.relative_to(ROOT).as_posix(),f) for f in files()]
        if bundle:
            b=pathlib.Path(tmp)/'Gio-history.bundle'
            if (ROOT/'.git').exists():
                subprocess.run(['git','bundle','create',str(b),'--all'],cwd=ROOT,check=True)
                subprocess.run(['git','bundle','verify',str(b)],cwd=ROOT,check=True)
            else:b=ROOT/'Gio-history.bundle'
            entries.append((b.name,b))
        write(path,entries,'Gio-source/')
def windows(path,release):
    exe = release/'gio.exe'
    if not 0 < exe.stat().st_size <= 64 * 1024 * 1024:
        raise ValueError('Invalid executable size')
    write(path,[('gio.exe',exe)],checksums=False)
    if path.stat().st_size > 48 * 1024 * 1024:
        raise ValueError('ZIP exceeds the updater limit')
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--bundle',action='store_true',help='Also archive all refs of this Git repository')
    parser.add_argument('--windows-only',action='store_true',help='Package the Windows release without a source snapshot')
    parser.add_argument('--target',default='x86_64-pc-windows-msvc',help='Rust target triple')
    parser.add_argument('--windows',action='store_true',help='Also package an already built Windows release')
    parser.add_argument('--out',type=pathlib.Path,default=ROOT/'dist')
    parser.add_argument('--name',default='Snapshot-'+datetime.datetime.now().strftime('%Y%m%d-%H%M%S'))
    args=parser.parse_args()
    if not all(c.isalnum() or c in '-_' for c in args.name):parser.error('invalid name')
    if not args.windows_only:
        snapshot(args.out/f'Gio-{VERSION}-{args.name}.zip',args.bundle)
    if args.windows or args.windows_only:
        windows(args.out/f'Gio-{VERSION}-Windows-x64.zip',ROOT/'target'/args.target/'release')
