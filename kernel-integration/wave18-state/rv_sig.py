import re
from pathlib import Path
mk=Path('/home/ubuntu/kernel2/crypto/asymmetric_keys/Makefile'); t=mk.read_text()
mk.write_text(re.sub(r'(?<![A-Za-z0-9_.-])signature_rust\.o(?![A-Za-z0-9_.-])','signature.o',t)); print('reverted signature')
