#!/bin/bash
set -u
W=/home/ubuntu/w18
while true; do
  if [ ! -f "$W/state/pools_paused" ] && ! tmux has-session -t v-sav1 2>/dev/null; then
    bash "$W/vm_launch.sh" >> "$W/supervise.log" 2>&1
  fi
  if [ -f "$W/state/cleanbuild.wanted" ] && [ ! -f "$W/state/k2c_relink.done" ] && ! tmux has-session -t cbuild 2>/dev/null; then
    tmux new -d -s cbuild "bash $W/cleanbuild3.sh" >> "$W/supervise.log" 2>&1
  fi
  if [ ! -f "$W/state/gate_paused" ] && [ ! -f "$W/state/gate_done" ] && ! tmux has-session -t gate 2>/dev/null; then
    tmux new -d -s gate "bash $W/gate_next.sh" >> "$W/supervise.log" 2>&1
  fi
  if [ ! -f "$W/state/gate_paused" ] && [ ! -f "$W/state/gate_done" ] && ! tmux has-session -t cgate 2>/dev/null; then
    tmux new -d -s cgate "bash $W/clean_gate.sh" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t sem1 2>/dev/null; then
    tmux new -d -s sem1 "bash $W/sem_runner2.sh sem1 0 3" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t sem2 2>/dev/null; then
    tmux new -d -s sem2 "bash $W/sem_runner2.sh sem2 1 3" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t sem3 2>/dev/null; then
    tmux new -d -s sem3 "bash $W/sem_runner2.sh sem3 2 3" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t statepush 2>/dev/null; then
    tmux new -d -s statepush "bash $W/statepush.sh" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t ftrend 2>/dev/null; then
    tmux new -d -s ftrend "bash $W/fidelity_trend.sh" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t capcheck 2>/dev/null; then
    tmux new -d -s capcheck "python3 -I $W/capbatch.py >> $W/capbatch.log 2>&1" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t harvest 2>/dev/null; then
    tmux new -d -s harvest "bash $W/harvest_loop.sh" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t jobs 2>/dev/null; then
    tmux new -d -s jobs "bash $W/jobs_supervise.sh" >> "$W/supervise.log" 2>&1
  fi
  if ! tmux has-session -t preserve 2>/dev/null; then
    tmux new -d -s preserve "bash $W/vm_preserve.sh" >> "$W/supervise.log" 2>&1
  fi
  sleep 120
done
