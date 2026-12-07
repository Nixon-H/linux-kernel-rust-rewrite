#!/bin/bash
set -u
W=/home/ubuntu/w18; cd "$W" || exit 1
for s in $(tmux ls 2>/dev/null | awk -F: '/^v-|^rep|^repair-|^preserve/ {print $1}'); do tmux kill-session -t "$s" 2>/dev/null; done
E=$W/env; C=$W/curl_chat.sh
chmod 700 "$C" "$W"/curl_chat_subq*.sh 2>/dev/null
start(){ tmux new -d -s "v-$1" "cd $W && SWARM_BASE=$W SWARM_ENV=$8 SWARM_CURL=$9 SWARM_TEMPERATURE=1 SWARM_NAMESPACE=$1 WAVE_OFFSET=${10} bash $W/vm_runner.sh '$2' '$1' $3 $4 $5 $6 $7 >> $W/waves/$1.launch.log 2>&1"; }
# Six SubQ keys: each takes a 5,000-file block of its own slice (offset 0).
start sq1 subq-savant-latest 10 21 5000 0 14 "$W/env.subq"  "$W/curl_chat_subq.sh"  0
start sq2 subq-savant-latest 10 21 5000 1 14 "$W/env.subq2" "$W/curl_chat_subq2.sh" 0
start sq3 subq-savant-latest 10 21 5000 2 14 "$W/env.subq3" "$W/curl_chat_subq3.sh" 0
start sq4 subq-savant-latest 10 21 5000 3 14 "$W/env.subq4" "$W/curl_chat_subq4.sh" 0
start sq5 subq-savant-latest 10 21 5000 4 14 "$W/env.subq5" "$W/curl_chat_subq5.sh" 0
start sq6 subq-savant-latest 10 21 5000 5 14 "$W/env.subq6" "$W/curl_chat_subq6.sh" 0
# OpenCode free model takes the remainder: same slices, starting after 5,000.
start sav1 subq-savant-1.4-free 20 21 5000 6 14 "$E" "$C" 0
start sav2 subq-savant-1.4-free 20 21 5000 7 14 "$E" "$C" 0
start sav3 subq-savant-1.4-free 20 21 5000 8 14 "$E" "$C" 0
start sav4 subq-savant-1.4-free 20 21 5000 9 14 "$E" "$C" 0
start sav5 subq-savant-1.4-free 20 21 5000 10 14 "$E" "$C" 0
start sav6 subq-savant-1.4-free 20 21 5000 11 14 "$E" "$C" 0
start beam1 beam-contributor 10 21 5000 12 14 "$E" "$C" 0
start ice1 iceman-contributor-free 10 21 5000 13 14 "$E" "$C" 0
# one repair pool on the free OpenCode model; drafts are never deleted
tmux new -d -s rep1 "bash $W/repair_runner.sh subq-savant-1.4-free rep1 $E $C 0 1 800 >> $W/repairs/rep1.launch.log 2>&1"
tmux new -d -s preserve "bash $W/vm_preserve.sh" 2>/dev/null || true
tmux ls
