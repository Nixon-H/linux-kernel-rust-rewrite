#!/bin/bash
set -u
W=/home/ubuntu/w18; cd "$W" || exit 1
for s in $(tmux ls 2>/dev/null | awk -F: '/^v-|^rep|^repair-|^preserve/ {print $1}'); do tmux kill-session -t "$s" 2>/dev/null; done
E=$W/env; C=$W/curl_chat.sh
chmod 700 "$C" "$W"/curl_chat_subq*.sh 2>/dev/null
COUNT=0
start(){ local d=$((COUNT*20)); COUNT=$((COUNT+1)); tmux new -d -s "v-$1" "sleep $d; cd $W && SWARM_BASE=$W SWARM_ENV=$8 SWARM_CURL=$9 SWARM_TEMPERATURE=1 SWARM_NAMESPACE=$1 bash $W/vm_runner.sh '$2' '$1' $3 $4 $5 $6 $7 >> $W/waves/$1.launch.log 2>&1"; }
# 26 shards total: SubQ 0-5, savant 6-17, Empero 18-25
start sq1 subq-savant-latest 10 21 5000 0 34 "$W/env.subq" "$W/curl_chat_subq.sh" 0
start sq2 subq-savant-latest 10 21 5000 1 34 "$W/env.subq2" "$W/curl_chat_subq2.sh" 0
start sq3 subq-savant-latest 10 21 5000 2 34 "$W/env.subq3" "$W/curl_chat_subq3.sh" 0
start sq4 subq-savant-latest 10 21 5000 3 34 "$W/env.subq4" "$W/curl_chat_subq4.sh" 0
start sq5 subq-savant-latest 10 21 5000 4 34 "$W/env.subq5" "$W/curl_chat_subq5.sh" 0
start sq6 subq-savant-latest 10 21 5000 5 34 "$W/env.subq6" "$W/curl_chat_subq6.sh" 0
start sav1 subq-savant-1.4-free 10 21 5000 6 34 "$E" "$C" 0
start sav2 subq-savant-1.4-free 10 21 5000 7 34 "$E" "$C" 0
start sav3 subq-savant-1.4-free 10 21 5000 8 34 "$E" "$C" 0
start sav4 subq-savant-1.4-free 10 21 5000 9 34 "$E" "$C" 0
start sav5 subq-savant-1.4-free 10 21 5000 10 34 "$E" "$C" 0
start sav6 subq-savant-1.4-free 10 21 5000 11 34 "$E" "$C" 0
start sav7 subq-savant-1.4-free 10 21 5000 12 34 "$E" "$C" 0
start sav8 subq-savant-1.4-free 10 21 5000 13 34 "$E" "$C" 0
start sav9 subq-savant-1.4-free 10 21 5000 14 34 "$E" "$C" 0
start sav10 subq-savant-1.4-free 10 21 5000 15 34 "$E" "$C" 0
start sav11 subq-savant-1.4-free 10 21 5000 16 34 "$E" "$C" 0
start sav12 subq-savant-1.4-free 10 21 5000 17 34 "$E" "$C" 0
start emp1 empero/otter-alpha 8 21 3000 18 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp2 empero/otter-alpha 8 21 3000 19 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp3 empero/otter-alpha 8 21 3000 20 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp4 empero/otter-alpha 8 21 3000 21 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp5 empero/otter-alpha 8 21 3000 22 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp6 empero/otter-alpha 8 21 3000 23 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp7 empero/otter-alpha 8 21 3000 24 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp8 empero/otter-alpha 8 21 3000 25 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp9 empero/otter-alpha 8 21 3000 26 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp10 empero/otter-alpha 8 21 3000 27 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp11 empero/otter-alpha 8 21 3000 28 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp12 empero/otter-alpha 8 21 3000 29 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp13 empero/otter-alpha 8 21 3000 30 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp14 empero/otter-alpha 8 21 3000 31 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp15 empero/otter-alpha 8 21 3000 32 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
start emp16 empero/otter-alpha 8 21 3000 33 34 "$W/env.empero" "$W/curl_chat_empero.sh" 0
tmux new -d -s rep1 "bash $W/repair_runner.sh subq-savant-1.4-free rep1 $E $C 0 1 800 6 >> $W/repairs/rep1.launch.log 2>&1"
tmux new -d -s preserve "bash $W/vm_preserve.sh" 2>/dev/null || true
tmux ls
