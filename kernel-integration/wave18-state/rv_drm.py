import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
for mkp,stem in [('drivers/gpu/drm/Makefile','drm_bridge_helper'),('drivers/gpu/drm/display/Makefile','drm_display_helper_mod')]:
    mk=root/mkp; t=mk.read_text()
    mk.write_text(re.sub(r'(?<![A-Za-z0-9_.-])'+stem+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t))
    print('reverted',stem)
