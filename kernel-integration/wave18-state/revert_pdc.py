import re
from pathlib import Path
mk=Path('/home/ubuntu/kernel2/drivers/acpi/Makefile'); t=mk.read_text()
mk.write_text(re.sub(r'(?<![A-Za-z0-9_.-])processor_pdc_rust\.o(?![A-Za-z0-9_.-])','processor_pdc.o',t))
print('reverted pdc')
