from pathlib import Path
p=Path('/home/ubuntu/zcode-lockdep-src/sound/soc/intel/common/soc-acpi-intel-hsw-bdw-match_rust.rs')
t=p.read_text().replace('kernel::export_symbol!(','kernel::export_c_symbol!(')
p.write_text(t)
h=Path('/home/ubuntu/zcode-lockdep-src/rust/bindings/bindings_helper.h')
s=h.read_text()
if 'sound/soc-acpi.h' not in s:
    h.write_text(s+'\n#include <sound/soc-acpi.h>\n')
print('patched')
