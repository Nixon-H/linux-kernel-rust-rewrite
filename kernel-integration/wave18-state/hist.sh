#!/bin/bash
cd /home/ubuntu/w18-evidence22/logs || exit 1
grep -h "cannot find type\|cannot find value\|cannot find function\|cannot find struct" chunk_*.log 2>/dev/null \
 | sed -E 's/.*cannot find (type|value|function|struct, variant or union type) .([A-Za-z0-9_]+).*/\1 \2/' \
 | sort | uniq -c | sort -rn | head -30
