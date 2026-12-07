import re
from pathlib import Path
mk=Path('/home/ubuntu/zcode-lockdep-src/sound/soc/intel/common/Makefile')
t=mk.read_text().replace('soc-acpi-intel-hda-match_rust.o','soc-acpi-intel-hda-match.o')
mk.write_text(t); print('reverted')
