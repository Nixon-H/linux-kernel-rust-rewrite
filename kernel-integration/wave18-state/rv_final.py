import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
targets=['drivers/clk/at91/clk-system','drivers/gpu/drm/nouveau/nvkm/falcon/qmgr','drivers/gpu/drm/nouveau/nvif/fifo','crypto/krb5/krb5_kdf','drivers/acpi/acpica/utlock','drivers/acpi/acpica/utdecode']
for t in targets:
    c=Path(t); stem=c.stem; d=c.parent
    while str(d)!='.' and not (root/d/'Makefile').is_file(): d=d.parent
    mk=root/d/'Makefile'
    if not mk.is_file(): continue
    s=mk.read_text(); s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', s)
    if s2!=s: mk.write_text(s2); print('reverted',t)
