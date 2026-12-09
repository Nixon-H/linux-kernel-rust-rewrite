from pathlib import Path
p=Path('/home/ubuntu/kernel2/net/xfrm/xfrm_state_rust.rs'); s=p.read_text()
s=s.replace("                    family,\n                ))\n        {\n            return;","                    family,\n                )))\n        {\n            return;")
s=s.replace("                    family,\n                ))\n        {\n            *error","                    family,\n                )))\n        {\n            *error")
p.write_text(s); print('ok')
