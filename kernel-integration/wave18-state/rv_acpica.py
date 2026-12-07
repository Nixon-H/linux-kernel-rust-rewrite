import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
mk=root/'drivers/acpi/acpica/Makefile'
t=mk.read_text()
found=re.findall(r'([A-Za-z0-9_-]+)_rust\.o', t)
print('acpica rust refs:',found)
t2=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_-]+)_rust\.o', r'\1.o', t)
if t2!=t: mk.write_text(t2); print('reverted all acpica rust refs')
