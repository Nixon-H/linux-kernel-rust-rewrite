import re
from pathlib import Path
mk=Path('/home/ubuntu/kernel2/drivers/gpu/drm/Makefile'); t=mk.read_text()
mk.write_text(re.sub(r'(?<![A-Za-z0-9_.-])drm_buddy_rust\.o(?![A-Za-z0-9_.-])','drm_buddy.o',t))
print('reverted drm_buddy')
