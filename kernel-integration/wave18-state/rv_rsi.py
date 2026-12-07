import re
from pathlib import Path
mk=Path('/home/ubuntu/kernel2/drivers/net/wireless/rsi/Makefile')
if mk.is_file():
    t=mk.read_text(); mk.write_text(re.sub(r'(?<![A-Za-z0-9_.-])rsi_91x_rust\.o(?![A-Za-z0-9_.-])','rsi_91x.o',t))
print('reverted')
