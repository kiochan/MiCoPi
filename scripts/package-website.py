"""Wrap a verified Windows development ZIP for the MiCoPi website catalogue, offline."""
import argparse
from datetime import datetime, timezone
import hashlib
import io
import json
from pathlib import Path
import re
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
MAX_ZIP = 511 * 1024 * 1024  # Leave room under the receiver's 512 MiB transport cap.


def build_identity(path, stream, commit):
    if not re.fullmatch('[a-f0-9]{40}', commit):
        raise ValueError('Expected the complete tested Git commit')
    stream.seek(0, io.SEEK_END)
    size = stream.tell()
    if not 0 < size <= MAX_ZIP:
        raise ValueError('Portable ZIP exceeds the website size limit or is empty')
    stream.seek(0)
    digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    checksum = path.with_suffix('.zip.sha256')
    if checksum.stat().st_size > 256 or checksum.read_text(encoding='ascii') != f'{digest}  {path.name}\n':
        raise ValueError('Portable checksum or filename mismatch')
    with zipfile.ZipFile(stream) as archive:
        names = archive.namelist()
        required = {'BUILD-INFO.json', 'MiCoPi.exe', 'micopi-cli.exe',
                    *(f'locales/{code}.json' for code in ('en', 'zh-CN', 'ja', 'ko'))}
        if (len(names) != len(set(names)) or not required.issubset(names)
                or not any(name.startswith('plugins/') and name.endswith('.dll') for name in names)
                or archive.getinfo('BUILD-INFO.json').file_size > 262144):
            raise ValueError('Incomplete or ambiguous portable package')
        info = json.loads(archive.read('BUILD-INFO.json'))
        if (not isinstance(info, dict) or info.get('commit') != commit
                or info.get('target') != 'x86_64-pc-windows-msvc' or info.get('kind') != 'development'):
            raise ValueError('Expected a Windows x64 development build of the tested commit')
        version = info.get('version')
        if (not isinstance(version, str) or not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?', version)
                or len(version) > 64 or path.name != f'MiCoPi-{version}-{commit[:12]}-Windows-x64.zip'):
            raise ValueError('Unexpected portable version or filename')
    return version, size, digest


def add_entry(archive, name, stream, size):
    entry = tarfile.TarInfo(name)
    entry.size = size
    archive.addfile(entry, stream)


def bundle(path, commit, output):
    if not output.name.endswith('.tar.gz'):
        raise ValueError('Expected a .tar.gz output')
    with path.open('rb') as stream:
        version, size, digest = build_identity(path, stream, commit)
        manifest = dict(schema=1, repository='kiochan/micopi', products=['micopi'], buildCommit=commit)
        metadata = dict(
            slug='micopi', title='MiCoPi', version=version, buildCommit=commit,
            summary='Portable development build of MiCoPi for Windows x64.',
            publishedAt=datetime.now(timezone.utc).isoformat(timespec='seconds').replace('+00:00', 'Z'),
            status='experimental', compatibility=['Windows 10 or 11 x64'],
            downloads=[dict(id='windows-x64', file=path.name, label='Download development build',
                            bytes=size, sha256=digest)],
        )
        notes = (f'---\n{json.dumps(metadata, indent=2)}\n---\n\n'
                 'Extract the complete ZIP and start MiCoPi.exe. Keep the plugins, DLLs and language '
                 'files in their extracted locations. Save a separate copy of important artwork.\n\n'
                 f'[Source for this build](https://github.com/kiochan/MiCoPi/tree/{commit})\n')
        output.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=output.parent, prefix='website-') as folder:
            staged = Path(folder) / 'bundle.tar.gz'
            with tarfile.open(staged, 'w:gz', compresslevel=1) as archive:
                for name, text in [('bundle.json', json.dumps(manifest)), ('products/micopi/release.md', notes)]:
                    data = text.encode('utf-8')
                    add_entry(archive, name, io.BytesIO(data), len(data))
                stream.seek(0)
                add_entry(archive, 'products/micopi/downloads/' + path.name, stream, size)
            staged.replace(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--zip', type=Path, required=True, help='Tested ZIP beside its .zip.sha256 file')
    parser.add_argument('--commit', required=True, help='Full commit from the successful main run')
    parser.add_argument('--output', type=Path, default=ROOT / 'target/artifacts/micopi-dev.tar.gz')
    args = parser.parse_args()
    bundle(args.zip, args.commit, args.output)
    print(f'Prepared development catalogue bundle at {args.output}')


if __name__ == '__main__':
    main()
