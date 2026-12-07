import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src')
for c in ['drivers/acpi/tiny-power-button.c','drivers/clk/actions/owl-divider.c','sound/soc/codecs/cs4271-spi.c','sound/soc/codecs/es8328-spi.c']:
    p=Path(c); stem=p.stem; mk=root/p.parent/'Makefile'
    t=mk.read_text()
    t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
    if t2!=t: mk.write_text(t2); print('reverted', c)
