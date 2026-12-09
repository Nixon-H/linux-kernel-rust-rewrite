#!/bin/bash
set -u
W=/home/ubuntu/w18; cd "$W" || exit 1
for s in $(tmux ls 2>/dev/null | awk -F: '/^v-|^rep|^repair-|^preserve/ {print $1}'); do tmux kill-session -t "$s" 2>/dev/null; done
E=$W/env; C=$W/curl_chat.sh
chmod 700 "$C" "$W"/curl_chat_subq*.sh 2>/dev/null
COUNT=0
start(){ local d=$((COUNT*20)); COUNT=$((COUNT+1)); tmux new -d -s "v-$1" "sleep $d; cd $W && SWARM_BASE=$W SWARM_ENV=$8 SWARM_CURL=$9 SWARM_TEMPERATURE=1 SWARM_NAMESPACE=$1 bash $W/vm_runner.sh '$2' '$1' $3 $4 $5 $6 $7 >> $W/waves/$1.launch.log 2>&1"; }
# 26 shards total: SubQ 0-5, savant 6-17, Empero 18-25
start sq1 subq-savant-latest 10 21 5000 0 38 "$W/env.subq" "$W/curl_chat_subq.sh" 0
start sq2 subq-savant-latest 10 21 5000 1 38 "$W/env.subq2" "$W/curl_chat_subq2.sh" 0
start sq3 subq-savant-latest 10 21 5000 2 38 "$W/env.subq3" "$W/curl_chat_subq3.sh" 0
start sq4 subq-savant-latest 10 21 5000 3 38 "$W/env.subq4" "$W/curl_chat_subq4.sh" 0
start sq5 subq-savant-latest 10 21 5000 4 38 "$W/env.subq5" "$W/curl_chat_subq5.sh" 0
start sq6 subq-savant-latest 10 21 5000 5 38 "$W/env.subq6" "$W/curl_chat_subq6.sh" 0
start sav1 subq-savant-1.4-free 10 21 5000 6 38 "$E" "$C" 0
start sav2 subq-savant-1.4-free 10 21 5000 7 38 "$E" "$C" 0
start sav3 subq-savant-1.4-free 10 21 5000 8 38 "$E" "$C" 0
start sav4 subq-savant-1.4-free 10 21 5000 9 38 "$E" "$C" 0
start sav5 subq-savant-1.4-free 10 21 5000 10 38 "$E" "$C" 0
start sav6 subq-savant-1.4-free 10 21 5000 11 38 "$E" "$C" 0
start sav7 subq-savant-1.4-free 10 21 5000 12 38 "$E" "$C" 0
start sav8 subq-savant-1.4-free 10 21 5000 13 38 "$E" "$C" 0
start sav9 subq-savant-1.4-free 10 21 5000 14 38 "$E" "$C" 0
start sav10 subq-savant-1.4-free 10 21 5000 15 38 "$E" "$C" 0
start sav11 subq-savant-1.4-free 10 21 5000 16 38 "$E" "$C" 0
start sav12 subq-savant-1.4-free 10 21 5000 17 38 "$E" "$C" 0
start emp1 subq-savant-1.4-free 8 21 3000 18 38 "$E" "$C" 0
start emp2 subq-savant-1.4-free 8 21 3000 19 38 "$E" "$C" 0
start emp3 subq-savant-1.4-free 8 21 3000 20 38 "$E" "$C" 0
start emp4 subq-savant-1.4-free 8 21 3000 21 38 "$E" "$C" 0
start emp5 subq-savant-1.4-free 8 21 3000 22 38 "$E" "$C" 0
start emp6 subq-savant-1.4-free 8 21 3000 23 38 "$E" "$C" 0
start emp7 subq-savant-1.4-free 8 21 3000 24 38 "$E" "$C" 0
start emp8 subq-savant-1.4-free 8 21 3000 25 38 "$E" "$C" 0
start or1 meta/muse-ember-1.1:free 8 21 5000 26 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or2 particle-ai/particle-1:free 8 21 5000 27 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or3 nvidia/nemotron-3-ultra-550b-a55b:free 8 21 5000 28 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or4 nvidia/nemotron-3.5-lightning:free 8 21 5000 29 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or5 scaledown/toolcall:free 8 21 5000 30 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or6 nvidia/nemotron-3.5-super-vl:free 8 21 5000 31 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or7 nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free 8 21 5000 32 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or8 google/gemma-4-31b-it:free 8 21 5000 33 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or9 google/gemma-4-26b-a4b-it:free 8 21 5000 34 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or10 recursive/flint-v1.1:free 8 21 5000 35 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or11 ~recursive/flint-latest:free 8 21 5000 36 38 "$E" "$W/curl_chat_openrouter.sh" 0
start or12 nvidia/nemotron-3.5-lightning:free 8 21 5000 37 38 "$E" "$W/curl_chat_openrouter.sh" 0
tmux new -d -s rep1 "bash $W/repair_runner.sh subq-savant-1.4-free rep1 $E $C 0 1 800 6 >> $W/repairs/rep1.launch.log 2>&1"
tmux new -d -s preserve "bash $W/vm_preserve.sh" 2>/dev/null || true
tmux ls
