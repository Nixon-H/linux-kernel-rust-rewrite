import re
from pathlib import Path
h=Path('/home/ubuntu/zcode-lockdep-src/rust/bindings/bindings_helper.h')
s=h.read_text().replace('\n#include <sound/soc-acpi.h>\n','')
h.write_text(s)
mk=Path('/home/ubuntu/zcode-lockdep-src/sound/soc/intel/common/Makefile')
t=mk.read_text().replace('soc-acpi-intel-hsw-bdw-match_rust.o','soc-acpi-intel-hsw-bdw-match.o')
mk.write_text(t)
print('undone')
