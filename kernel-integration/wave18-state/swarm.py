#!/usr/bin/env python3
"""OpenCode inference swarm runner.

Durable local orchestration tool; it does not belong to the kernel repository and
must never print or persist the API key. Jobs are JSON objects in a manifest:
  {"name":"...", "worker":"w01", "prompt":"...", "verify_prompt":"..."}
The runner keeps a persistent x-opencode-session per worker for cache reuse.
"""
import concurrent.futures as cf
import datetime as dt
import json
import os
from pathlib import Path
import random
import re
import sys
import threading
import time
import subprocess
import tempfile
import urllib.error
import urllib.request
import uuid

BASE = Path(os.environ.get('SWARM_BASE', '/home/ubuntu/w18'))
ENV = Path(os.environ.get('SWARM_ENV', str(BASE / 'env')))
SESSIONS_FILE = BASE / 'worker_sessions.json'
NAMESPACE = os.environ.get('SWARM_NAMESPACE', '')
OUTROOT = Path(os.environ.get('SWARM_OUTROOT', '/tmp/opencode-swarm'))
LOCK = threading.Lock()


def load_env():
    vals = {}
    for line in ENV.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith('#'):
            continue
        if line.startswith('export '):
            line = line[7:].strip()
        if '=' in line:
            k, v = line.split('=', 1)
            vals[k] = v.strip().strip('"').strip("'")
    return vals


def load_sessions():
    if SESSIONS_FILE.exists():
        try:
            data = json.loads(SESSIONS_FILE.read_text())
            return data if isinstance(data, dict) else {}
        except (json.JSONDecodeError, OSError, UnicodeDecodeError):
            # concurrent writers can leave a torn file; self-heal
            return {}
    return {}


def save_sessions(s):
    tmp = SESSIONS_FILE.with_suffix('.tmp.%d' % os.getpid())
    tmp.write_text(json.dumps(s, indent=2, sort_keys=True) + '\n')
    os.chmod(tmp, 0o600)
    tmp.replace(SESSIONS_FILE)


def session_for(worker):
    # One persistent session per worker. Sessions must never be shared across
    # concurrent requests: interleaved prompts corrupt each other's context, as
    # observed on 2026-12-07 (off-topic replies under a single shared session).
    sessions = load_sessions()
    if worker not in sessions:
        with LOCK:
            sessions = load_sessions()
            if worker not in sessions:
                sessions[worker] = str(uuid.uuid4())
                save_sessions(sessions)
    return sessions[worker]


def post_chat(api_url, key, model, worker, messages, timeout=240, max_retries=5):
    sid = session_for(NAMESPACE + ":" + model + ":" + worker)
    body = json.dumps({
        'model': model,
        'messages': messages,
        'temperature': float(os.environ.get('SWARM_TEMPERATURE', '0.1')),
        'stream': False,
        'max_tokens': 32768,
        'reasoning_effort': os.environ.get('SWARM_REASONING', 'low'),
    }).encode()
    delay = 2.0
    last = None
    bodydir = OUTROOT / 'bodies'
    bodydir.mkdir(parents=True, exist_ok=True)
    for attempt in range(max_retries + 1):
        fd, bodyfile = tempfile.mkstemp(prefix='chat-', suffix='.json', dir=bodydir)
        try:
            with os.fdopen(fd, 'wb') as f:
                f.write(body)
            os.chmod(bodyfile, 0o600)
            cp = subprocess.run(
                [os.environ.get('SWARM_CURL', '/home/nixon/.config/opencode-swarm/curl_chat.sh'), bodyfile, sid],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout + 30,
            )
            out = cp.stdout.decode('utf-8', 'replace')
            marker = '\n__HTTP_STATUS__:'
            if marker in out:
                payload_text, status_text = out.rsplit(marker, 1)
                status = int(status_text.strip().splitlines()[0])
            else:
                payload_text, status = out, 0
            if cp.returncode == 0 and status == 200:
                return {'ok': True, 'worker': worker, 'session': sid, 'response': json.loads(payload_text)}
            last = {'ok': False, 'worker': worker, 'session': sid, 'status': status,
                    'error': (payload_text + cp.stderr.decode('utf-8', 'replace'))[:2000]}
            transient = status in (0, 408, 409, 425, 429, 500, 502, 503, 504) or (status == 403 and '1010' in payload_text)
            if not transient or attempt == max_retries:
                return last
        except Exception as e:
            last = {'ok': False, 'worker': worker, 'session': sid, 'error': type(e).__name__ + ': ' + str(e)}
            if attempt == max_retries:
                return last
        finally:
            try:
                os.unlink(bodyfile)
            except OSError:
                pass
        time.sleep(delay + random.random())
        delay = min(delay * 2, 45)
    return last

def text_of(resp):
    try:
        return resp['response']['choices'][0]['message']['content'] or ''
    except Exception:
        return ''


def one(job, api_url, key, model, outdir):
    name = re.sub(r'[^A-Za-z0-9_.-]+', '_', job['name'])
    worker = job.get('worker') or ('w%02d' % (hash(name) % 50 + 1))
    system = job.get('system') or (
        'You are a meticulous Linux kernel Rust migration engineer. Produce complete, exact, '
        'evidence-oriented work. Do not omit difficult cases. Clearly mark uncertainty. Never claim validation you did not perform. ALWAYS answer with a single ```rust code block containing the full file. Types, structs and macros defined inside the driver are not a reason to refuse: mirror them locally in Rust. Never reply with an explanation instead of code.'
    )
    messages = [
        {'role': 'system', 'content': system},
        {'role': 'user', 'content': job['prompt']},
    ]
    started = time.time()
    # Avoid a zero-offset thundering herd; worker assignment remains persistent.
    time.sleep((int(re.sub(r'\D', '', worker) or 0) % 50) * 0.13 + random.random() * 0.5)
    res = post_chat(api_url, key, job.get('model', model), worker, messages)
    text = text_of(res)
    record = {
        'name': name, 'worker': worker, 'session': res.get('session'), 'ok': bool(res.get('ok')),
        'elapsed_sec': round(time.time() - started, 3), 'text_chars': len(text), 'result': res,
    }
    (outdir / (name + '.json')).write_text(json.dumps(record, indent=2, sort_keys=True) + '\n')
    (outdir / (name + '.md')).write_text(text)
    verify = {'skipped': True}
    if res.get('ok') and job.get('verify_prompt'):
        vp = job['verify_prompt'].replace('{ARTIFACT}', text)
        vworker = 'verify-' + worker
        vres = post_chat(api_url, key, job.get('verify_model', 'deepseek-v4.1-flash'), vworker, [
            {'role': 'system', 'content': 'You are an adversarial independent verifier. Check every material claim and line-level semantic detail. Do not rewrite unless needed; report concrete defects with severity.'},
            {'role': 'user', 'content': vp},
        ])
        vtext = text_of(vres)
        verify = {'ok': bool(vres.get('ok')), 'worker': vworker, 'session': vres.get('session'), 'text_chars': len(vtext)}
        (outdir / (name + '.verify.json')).write_text(json.dumps({'verify': verify, 'result': vres}, indent=2, sort_keys=True) + '\n')
        (outdir / (name + '.verify.md')).write_text(vtext)
    return {'name': name, 'worker': worker, 'ok': bool(res.get('ok')), 'chars': len(text), 'verify': verify}


def main():
    if len(sys.argv) < 2:
        print('usage: swarm.py MANIFEST.json [concurrency]', file=sys.stderr)
        return 2
    manifest = Path(sys.argv[1])
    jobs = json.loads(manifest.read_text())
    if isinstance(jobs, dict):
        jobs = jobs['jobs']
    conc = int(sys.argv[2]) if len(sys.argv) > 2 else min(50, len(jobs))
    env = load_env()
    key = env.get('OPENCODE_API_KEY')
    api_url = env.get('OPENCODE_API_URL', 'https://opencode.ai/inference/go/openai/v1/chat/completions')
    if not key:
        raise SystemExit('OPENCODE_API_KEY missing')
    model = os.environ.get('OPENCODE_MODEL') or env.get('OPENCODE_MODEL') or 'deepseek-v4.1-flash'
    stamp = dt.datetime.now().strftime('%Y%m%d-%H%M%S')
    outdir = OUTROOT / stamp
    outdir.mkdir(parents=True, exist_ok=True)
    (outdir / 'manifest.json').write_text(json.dumps(jobs, indent=2) + '\n')
    print(f'swarm-start jobs={len(jobs)} concurrency={conc} model={model} out={outdir}', flush=True)
    results = []
    with cf.ThreadPoolExecutor(max_workers=conc) as ex:
        futs = {ex.submit(one, j, api_url, key, model, outdir): j for j in jobs}
        done = 0
        for fut in cf.as_completed(futs):
            try:
                r = fut.result()
            except Exception as e:
                r = {'name': futs[fut].get('name', '?'), 'ok': False, 'error': type(e).__name__ + ': ' + str(e)}
            results.append(r)
            done += 1
            print(f"swarm-progress {done}/{len(jobs)} {r.get('name')} ok={r.get('ok')} chars={r.get('chars', 0)}", flush=True)
    summary = {'completed': len(results), 'ok': sum(bool(x.get('ok')) for x in results), 'results': results}
    (outdir / 'summary.json').write_text(json.dumps(summary, indent=2, sort_keys=True) + '\n')
    print(f"swarm-complete ok={summary['ok']}/{len(results)} out={outdir}", flush=True)
    return 0 if summary['ok'] == len(results) else 1

if __name__ == '__main__':
    raise SystemExit(main())
