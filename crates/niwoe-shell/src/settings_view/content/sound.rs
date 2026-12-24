fn build_sound_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let snapshot = ctx.audio_snapshot;
    if snapshot.service != AudioServiceState::Running {
        let none = FormRow::new(
            t!("Audio status unavailable"),
            t!("The status of the audio devices could not be read."),
            None,
        );
        return build_form_page(ctx, vec![form_card(ctx, "", [none])]);
    }
    let device = |list, ids: &[&'static str], devices: &[AudioDevice]| {
        if devices.is_empty() {
            return vec![fact_row(t!("Device"), t!("None found"))];
        }
        let choices = ids
            .iter()
            .zip(devices)
            .map(|(id, device)| (*id, device.name.as_str(), device.is_default));
        list_rows(ctx, list, (t!("Device"), ""), t!("Not set"), choices)
    };
    let mut output = device(LIST_SOUND_OUTPUT, AUDIO_OUTPUT_IDS, &snapshot.outputs);
    let mut input = device(LIST_SOUND_INPUT, AUDIO_INPUT_IDS, &snapshot.inputs);
    for (rows, flow, slider, mute) in [
        (&mut output, Flow::Out, VOLUME_SLIDER, "mute-toggle"),
        (&mut input, Flow::In, INPUT_SLIDER, "input-mute-toggle"),
    ] {
        let Some(default) = snapshot.default_of(flow) else {
            continue;
        };
        let asked = ctx.volume.filter(|(of, _)| *of == flow);
        let slider = Slider {
            id: slider,
            percent: asked.map(|(_, volume)| volume).or(default.volume_percent),
            quiet: default.muted,
        };
        rows.push(FormRow::new(t!("Volume"), "", Some(Box::new(slider))));
        // One action for both ways.
        let mute = Switch {
            on: default.muted,
            ids: [mute; 2],
        };
        rows.push(FormRow::new(t!("Mute"), "", Some(Box::new(mute))));
    }
    if snapshot.default_input.is_some() {
        input.push(mic_test_row(snapshot.mic_test));
    }
    build_form_page(
        ctx,
        vec![
            form_card(ctx, t!("Output"), output),
            form_card(ctx, t!("Microphone"), input),
        ],
    )
}

fn mic_test_row(test: MicTest) -> FormRow {
    let note = match test {
        MicTest::Idle => t!("Records four seconds and plays them back."),
        MicTest::Recording => t!("Speak now …"),
        MicTest::Playing => t!("Playing it back …"),
        MicTest::Silent => t!("Nothing was heard. Is the microphone muted?"),
        MicTest::Failed => t!("The microphone could not be used."),
    };
    let button = FormButton {
        id: (!test.busy()).then_some("mic-test"),
        label: t!("Test##microphone").into(),
        primary: false,
    };
    FormRow::new(t!("Test microphone"), note, Some(Box::new(button)))
}
