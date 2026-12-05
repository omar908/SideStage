"""Validate the release PE without executing it."""
import struct
import sys
from pathlib import Path

blob = Path(sys.argv[1]).read_bytes()
pe = struct.unpack_from('<I', blob, 0x3C)[0]
if blob[:2] != b'MZ' or blob[pe:pe + 4] != b'PE\0\0':
    raise SystemExit('Not a PE executable')
machine, count = struct.unpack_from('<HH', blob, pe + 4)
opt_size = struct.unpack_from('<H', blob, pe + 20)[0]
opt = pe + 24
if machine != 0x8664 or struct.unpack_from('<H', blob, opt)[0] != 0x20B:
    raise SystemExit('Expected Windows x64 PE32+')
if struct.unpack_from('<H', blob, opt + 68)[0] != 2:
    raise SystemExit('Expected console-free Windows GUI subsystem')
sections = []
for index in range(count):
    offset = opt + opt_size + index * 40
    virtual_size, rva, raw_size, raw = struct.unpack_from('<IIII', blob, offset + 8)
    sections.append((rva, max(virtual_size, raw_size), raw))
def file_offset(rva):
    for start, length, raw in sections:
        if start <= rva < start + length:
            return raw + rva - start
    raise SystemExit('Invalid import RVA')
imports = []
rva = struct.unpack_from('<I', blob, opt + 112 + 8)[0]
if rva:
    offset = file_offset(rva)
    while any(blob[offset:offset + 20]):
        name = file_offset(struct.unpack_from('<I', blob, offset + 12)[0])
        end = blob.index(0, name)
        imports.append(blob[name:end].decode('ascii'))
        offset += 20
if any(name.lower().startswith(('vcruntime', 'msvcp')) for name in imports):
    raise SystemExit('Release still requires a separate Visual C++ runtime')
# Require the application icon in the compiled PE, not just an ICO in the tree.
resource_rva = struct.unpack_from('<I', blob, opt + 112 + 16)[0]
if not resource_rva:
    raise SystemExit('Missing Windows resources')
resource_root = file_offset(resource_rva)
def resource_entries(relative):
    offset = resource_root + relative
    named, ids = struct.unpack_from('<HH', blob, offset + 12)
    return dict(struct.unpack_from('<II', blob, offset + 16 + i * 8)
                for i in range(named + ids))
def child_directory(entries, key):
    value = entries.get(key, 0)
    if not value & 0x80000000:
        raise SystemExit('Missing application icon resource')
    return resource_entries(value & 0x7fffffff)
root_entries = resource_entries(0)
icons = child_directory(root_entries, 3)  # RT_ICON
language_entries = child_directory(child_directory(root_entries, 14), 1)  # RT_GROUP_ICON, ID 1
leaf = next(iter(language_entries.values()))
if leaf & 0x80000000:
    raise SystemExit('Invalid icon language resource')
data_rva, length = struct.unpack_from('<II', blob, resource_root + leaf)
group = blob[file_offset(data_rva):file_offset(data_rva) + length]
reserved, kind, icon_count = struct.unpack_from('<HHH', group)
if reserved or kind != 1 or len(group) != 6 + icon_count * 14:
    raise SystemExit('Invalid application icon group')
sizes = set()
for i in range(icon_count):
    width, height = struct.unpack_from('<BB', group, 6 + i * 14)
    image_id = struct.unpack_from('<H', group, 6 + i * 14 + 12)[0]
    if image_id not in icons or width != height:
        raise SystemExit('Incomplete application icon images')
    sizes.add(width or 256)
if not {16, 32, 48, 256}.issubset(sizes):
    raise SystemExit('Missing small/large application icon sizes')
print('Verified Windows x64 GUI executable, static VC++ runtime, and multi-resolution icon')
