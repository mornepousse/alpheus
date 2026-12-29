# alpheus-captures: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                The captures' pure half: the flow of one capture, the frame and the models around it
  output/               What a capture leaves: the delivery and its worker, the paths, the recorder and the external tools
    deliver.rs          What the worker thread does with a frame: cut, encode, copy or save, and say how it ended
    delivery.rs         `Delivery`, where a capture goes, and under what name
    paths.rs            Where a screenshot or a recording is saved, what it is called, and the recorder's geometry
    record.rs           The screen recording: the recorder child, started, stopped with SIGINT, judged by its file
    tool_files.rs       `ToolFiles`, the private files of one tool run
    tools.rs            The external tools of a capture: an annotation editor and a text recognizer
  pick/                 The colour picker's model: the frozen frame, the lens, the value's text, the pick and its state
    lens.rs             The lens of the colour picker: its size, its zoom and where it goes
    pick_input.rs       `PickInput`, what the surface tells the picker
    pick_state.rs       `PickState`, where a pick stands
    picker.rs           `Picker`, one pick in progress
    shot.rs             The colour picker's model: the frame read under the pointer, the lens and the value's text
    value.rs            The text of a picked colour, as `[captures] pick_format` writes it
  pixels/               The pixels of a capture: the frame, its formats, the output's turn and scale, a rectangle, the PNG
    encode.rs           The PNG writer of a capture: RGBA bytes in, PNG bytes out
    format.rs           `Format`, the pixel layouts a capture is read in
    frame.rs            The frame of a capture and its maths: pixel formats, stride, crop, the output's scale and rotation
    rect.rs             `Rect`, a rectangle of whole pixels
    transform.rs        `Transform`, how an output shows its buffer, and the maths of its turns and mirrors
  request/              What a capture verb asks for: the scope and the goal, the tools named, the plan or the refusal
    goal.rs             `Goal`, what becomes of the capture
    job.rs              `Job`, one capture: a scope and a goal
    plan.rs             `Plan`, what a verb asks for, and the plan of each verb
    refusal.rs          `Refusal`, why a verb does nothing
    scope.rs            `Scope`, what is captured
    tools.rs            `Tools`, which external tools `[captures]` names
  select/               The area selector's model: the keys and the inputs, the selection, its state and its label's place
    label.rs            Where the label of a selection goes
    sel_input.rs        `SelInput`, what the surface tells the selection
    sel_key.rs          `SelKey`, the keys the selector answers to
    sel_state.rs        `SelState`, where a selection stands
    selection.rs        The area selector's model: what a pointer and a keyboard make of a selection on one output
  steps/                One capture from its verb to its end: the flow, its steps, the answers it takes, the ending and its notice
    cause.rs            `Cause`, why a copy or a save failed, in the notice's words
    finish.rs           `Finish`, how a capture ended
    notice.rs           `Notice`, the notice an ending gives
    pick_answer.rs      `PickAnswer`, what the colour picker answered
    selector_answer.rs  `SelectorAnswer`, what the area selector answered
    step.rs             `Step`, what the glue does next
    tool_end.rs         `ToolEnd`, what the external tool of an annotation or a text recognition came to
    flow/               The pure flow of a capture (`plan`, `Flow`, `Finish`, `notice`); the files beside it are the pipeline
      stage.rs          `Stage`, where a capture stands
```
