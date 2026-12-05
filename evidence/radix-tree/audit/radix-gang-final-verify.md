- BLOCKER: none
- MAJOR: none
- MINOR: none

Static comparison only; assuming `next_chunk`/`next_slot`/`rt_iter_retry`/`rt_is_internal` match the stated C primitives, loop structure, retry+`next_slot`, NULL/internal handling, indexing, `max_items`, tagged and tag-slot behavior match for valid inputs. No runtime validation performed.