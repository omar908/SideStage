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
print('Verified Windows x64 GUI executable with static VC++ runtime')
