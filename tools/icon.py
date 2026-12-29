"""Rasterize the source vector at each native size. Requires librsvg's rsvg-convert."""
from pathlib import Path
import struct
import subprocess

assets = Path(__file__).resolve().parents[1] / 'assets'
sizes = (16, 24, 32, 48, 64, 128, 256)
header = bytearray(struct.pack('<HHH', 0, 1, len(sizes)))
body = bytearray()
for side in sizes:
    png = subprocess.check_output(['rsvg-convert', '-w', str(side), '-h', str(side), assets / 'hasaki.svg'])
    assert struct.unpack_from('>II', png, 16) == (side, side)
    header += struct.pack('<BBBBHHII', side % 256, side % 256, 0, 0, 1, 32,
                          len(png), 6 + 16 * len(sizes) + len(body))
    body += png
(assets / 'hasaki.ico').write_bytes(header + body)

# PNG-based icon family supported by macOS 14+, including Retina representations.
chunks = bytearray()
for tag, side in [('icp4', 16), ('icp5', 32), ('icp6', 64), ('ic07', 128),
                  ('ic08', 256), ('ic09', 512), ('ic10', 1024), ('ic11', 32),
                  ('ic12', 64), ('ic13', 256), ('ic14', 512)]:
    png = subprocess.check_output(['rsvg-convert', '-w', str(side), '-h', str(side), assets / 'hasaki.svg'])
    chunks += struct.pack('>4sI', tag.encode(), len(png) + 8) + png
(assets / 'Hasaki.icns').write_bytes(struct.pack('>4sI', b'icns', len(chunks)+8) + chunks)
