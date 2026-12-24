#!/usr/bin/env python3
"""Migration transcription scaffold generator.

For a target C file, emits a Rust skeleton where:
- every upstream function definition is extracted VERBATIM into adjacent
  comments (killing the memory-transcription trap class — the transcriber
  fills bodies with source text in view, never from memory)
- EXPORT_SYMBOL analysis pre-generates export_c_symbol registrations with
  exact upstream GPL/plain matrix
- extern dependencies are listed with bindgen availability status

The scaffold is NOT compilable output — it is the disciplined starting
surface. Composition decisions (macros, inlines, config variants) remain
human/agent transcription work, but never from memory.

usage: scaffold_migration.py <c-file> [--pristine-root ROOT] [--bindings BINDINGS_RS]
"""
import re, os, sys, json

PRISTINE = '/home/nixon/kernel-build-env/pristine-7.3.7'
BINDINGS = '/home/nixon/kernel-build-env/build/rust/bindings/bindings_generated.rs'

def strip_comments(text):
    # preserve line count for readability but remove comment content
    def blank(m):
        return ''.join('\n' if c == '\n' else ' ' for c in m.group(0))
    text = re.sub(r'/\*.*?\*/', blank, text, flags=re.S)
    return text

def extract_functions(text):
    """extract top-level function definitions using the kernel-style invariant:
    a function body's opening brace sits at column 0 on its own line (or after
    the parameter list), and the signature is the contiguous lines above it.
    Prototypes end in ';' and never reach a brace."""
    stripped = strip_comments(text)
    lines = stripped.split('\n')
    orig_lines = text.split('\n')
    funcs = []
    n = len(lines)
    # phase 1: find candidate brace lines
    i = 0
    while i < n:
        line = lines[i]
        if re.match(r'^\{', line):
            # scan backwards over the signature (contiguous non-blank,
            # non-preprocessor lines not ending in ';' or '}')
            j = i - 1
            sig_end = i - 1
            # skip blank lines immediately above
            while j >= 0 and not lines[j].strip():
                j -= 1
            sig_end = j
            # walk up while lines are part of the signature
            sig_start = j
            while sig_start - 1 >= 0:
                prev = lines[sig_start - 1]
                if not prev.strip() or prev.startswith('#'):
                    break
                if prev.rstrip().endswith((';', '}')):
                    break
                # a line starting at column 0 with content that itself ends in ')'
                # or contains the function name — keep walking while lines look
                # like continuation (indented) or the declarator start
                sig_start -= 1
                if re.match(r'^[A-Za-z_]', prev) and '(' in prev:
                    # plausible declarator start — include and stop
                    sig_start -= 1
                    break
            sig_start = max(sig_start, 0)
            sig_text = '\n'.join(lines[sig_start:sig_end + 1])
            m = re.search(r'([A-Za-z_]\w*)\s*\(', sig_text)
            # extract function name: last identifier before the first '(' of the
            # parameter list — heuristic: find outermost parens group
            name = None
            mm = re.search(r'(?<![\w])([A-Za-z_]\w*)\s*\([^()]*$', sig_text, re.S)
            if mm:
                name = mm.group(1)
            else:
                # multi-line params: name is identifier before first '('
                m2 = re.search(r'([A-Za-z_]\w*)\s*\(', sig_text)
                if m2:
                    name = m2.group(1)
            if name and name not in ('if', 'for', 'while', 'switch', 'sizeof', 'export', 'EXPORT_SYMBOL', 'EXPORT_SYMBOL_GPL'):
                # check the signature is not a struct/union/enum initializer:
                if not re.search(r'\b(struct|union|enum)\s+\w+\s*(\[\])?\s*=\s*$', sig_text) and \
                   not sig_text.rstrip().endswith(('=', ',')):
                    # find body end by brace matching from i
                    bdepth = 0
                    k = i
                    body_end = i
                    while k < n:
                        for ch in lines[k]:
                            if ch == '{':
                                bdepth += 1
                            elif ch == '}':
                                bdepth -= 1
                                if bdepth == 0:
                                    body_end = k
                                    break
                        if bdepth == 0 and k == body_end and body_end != i:
                            break
                        if bdepth == 0:
                            break
                        k += 1
                    full = '\n'.join(orig_lines[sig_start:body_end + 1])
                    funcs.append((name, sig_start, body_end, full))
                    i = body_end + 1
                    continue
        i += 1
    return funcs

def extract_exports(text):
    out = []
    for m in re.finditer(r'EXPORT_SYMBOL(_GPL)?\s*\(\s*([A-Za-z_]\w*)\s*\)', text):
        out.append((m.group(2), bool(m.group(1))))
    return out

def main():
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(1)
    target = sys.argv[1]
    path = target if os.path.exists(target) else os.path.join(PRISTINE, target)
    if not os.path.exists(path):
        print(f'not found: {path}')
        sys.exit(1)
    text = open(path, errors='replace').read()
    funcs = extract_functions(text)
    exports = extract_exports(text)
    export_names = {n for n, _ in exports}

    print(f'// ===== scaffold for {target} =====')
    print(f'// functions detected: {len(funcs)}  exports: {len(exports)}')
    print()
    print('// ----- export registration matrix (exact upstream) -----')
    for name, gpl in exports:
        macro = 'export_c_symbol_gpl!' if gpl else 'export_c_symbol!'
        print(f'// kernel::{macro}({name});')
    print()
    for name, ss, se, full in funcs:
        vis = 'EXPORTED' if name in export_names else 'static/internal'
        print(f'// ----- {name} ({vis}) upstream lines {ss + 1}-{se + 1} -----')
        for l in full.split('\n'):
            print(f'// {l}')
        print(f'// [TRANSCRIBE: {name}]')
        print()

if __name__ == '__main__':
    main()
