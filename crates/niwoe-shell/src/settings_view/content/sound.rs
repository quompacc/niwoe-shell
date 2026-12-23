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
    if let Some(default) = &snapshot.default_output {
        let slider = Slider {
            id: VOLUME_SLIDER,
            percent: ctx.volume.or(default.volume_percent),
            quiet: default.muted,
        };
        output.push(FormRow::new(t!("Volume"), "", Some(Box::new(slider))));
        // One action for both ways.
        let mute = Switch {
            on: default.muted,
            ids: ["mute-toggle"; 2],
        };
        output.push(FormRow::new(t!("Mute"), "", Some(Box::new(mute))));
    }
    let input = device(LIST_SOUND_INPUT, AUDIO_INPUT_IDS, &snapshot.inputs);
    build_form_page(
        ctx,
        vec![
            form_card(ctx, t!("Output"), output),
            form_card(ctx, t!("Microphone"), input),
        ],
    )
}
