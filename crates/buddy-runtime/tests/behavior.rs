use buddy_project::*;
use buddy_runtime::*;
use serde_json::{json, Value};

fn data(bindings: Value) -> ValidatedProject {
    let mut project: Project = parse_json(
        include_bytes!("../../../examples/typing-cat/buddy.project.json"),
        "project",
    )
    .unwrap();
    project.defaults.movement_enabled = true;
    project.bindings = serde_json::from_value(bindings).unwrap();
    let character = parse_json(
        include_bytes!("../../../examples/typing-cat/character/manifest.json"),
        "manifest",
    )
    .unwrap();
    validate_parts(project, character).unwrap()
}
fn runtime(bindings: Value) -> Runtime {
    with_project(data(bindings))
}
fn with_project(project: ValidatedProject) -> Runtime {
    Runtime::new(
        project,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    )
}
fn shot(id: &str, key: &str, animation: &str, priority: u8) -> Value {
    json!({"id":id,"trigger":{"type":"keyDown","code":key},"effect":{"type":"playAnimation","animation":animation,"priority":priority}})
}
fn movement(key: &str, x: f64, y: f64) -> Value {
    json!({"id":key,"trigger":{"type":"whileKeyDown","code":key},"effect":{"type":"move","x":x,"y":y,"speedDipPerSecond":100,"animation":"walk"}})
}
fn down(runtime: &mut Runtime, now: u64, code: &str) {
    runtime.handle(
        now,
        InputEvent::KeyDown {
            code: code.into(),
            repeat: false,
        },
    );
}

#[test]
fn overlay_appearance_runs_once_per_show_and_yields_to_input() {
    let mut buddy = runtime(json!([
        {"id":"first","trigger":{"type":"firstShown"},"effect":{"type":"playAnimation","animation":"celebrate","priority":100,"interruption":"finish"}},
        {"id":"again","trigger":{"type":"shownAgain"},"effect":{"type":"playAnimation","animation":"jump"}},
        shot("key", "KeyA", "click", 0),
    ]));
    buddy.set_overlay_visible(0, false);
    buddy.tick(500);
    assert_eq!(buddy.state().animation, "idle");
    buddy.set_overlay_visible(510, true);
    buddy.tick(510);
    assert_eq!(buddy.state().animation, "celebrate");
    let first = buddy.state().action_instance_id;
    buddy.set_overlay_visible(520, true);
    buddy.tick(520);
    assert_eq!(buddy.state().action_instance_id, first);
    down(&mut buddy, 530, "KeyA");
    buddy.tick(530);
    assert_eq!(buddy.state().animation, "click");
    buddy.set_overlay_visible(800, false);
    buddy.set_overlay_visible(900, true);
    buddy.tick(900);
    assert_eq!(buddy.state().animation, "jump");
}

#[test]
fn show_again_respects_cooldown_when_the_player_resets_input() {
    let mut buddy = runtime(json!([
        {"id":"again","trigger":{"type":"shownAgain"},"effect":{"type":"playAnimation","animation":"jump","durationMs":100,"cooldownMs":1000}}
    ]));
    buddy.set_overlay_visible(0, false);
    buddy.set_overlay_visible(10, true);
    buddy.tick(10);
    for (hide, show, expected) in [(100, 200, "jump"), (300, 500, "idle"), (1100, 1200, "jump")] {
        let mut controls = buddy.controls();
        controls.active = false;
        buddy.set_controls(hide, controls);
        buddy.set_overlay_visible(hide, false);
        controls.active = true;
        buddy.set_controls(show, controls);
        buddy.set_overlay_visible(show, true);
        buddy.handle(
            show,
            InputEvent::Rearm {
                keys: vec![],
                buttons: vec![],
            },
        );
        buddy.tick(show);
        assert_eq!(buddy.state().animation, expected);
    }
}

#[test]
fn idle_timer_keeps_direction_changes_but_restarts_after_an_input_reaction() {
    let mut buddy = runtime(json!([
        {"id":"glance","trigger":{"type":"cursorMove"},"effect":{"type":"faceCursor","directions":{"upLeft":{"animation":"typing"}}}},
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{"type":"playAnimation","animation":"celebrate","durationMs":100}},
        shot("key", "KeyA", "click", 0),
    ]));
    buddy.handle(990, InputEvent::CursorMove { x: 2.0, y: 2.0 });
    assert_eq!(buddy.state().animation, "typing");
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(999);
    assert_eq!(buddy.next_deadline_ms(), Some(1000));
    buddy.tick(1000);
    assert_eq!(buddy.state().animation, "celebrate");
    buddy.tick(1100);
    assert_eq!(buddy.state().animation, "typing");
    down(&mut buddy, 2100, "KeyA");
    buddy.tick(2100);
    assert_eq!(buddy.state().animation, "click");
    buddy.tick(2267);
    buddy.tick(3266);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(3267);
    assert_eq!(buddy.state().animation, "celebrate");
}

#[test]
fn idle_timer_restarts_when_following_and_ignores_a_pointer_within_the_stop_distance() {
    let mut project = data(json!([
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{"type":"playAnimation","animation":"celebrate"}},
    ]));
    project.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled": true, "stopDistanceDip": 40,
            "bands": [{"minDistanceDip": 0, "speedDipPerSecond": 100, "animation": "walk"}]
        }))
        .unwrap(),
    );
    let mut buddy = Runtime::new(
        validate_parts(project.project, project.character).unwrap(),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    buddy.handle(990, InputEvent::CursorMove { x: 180.0, y: 150.0 });
    buddy.tick(990);
    assert_eq!(buddy.next_deadline_ms(), Some(1000));
    buddy.handle(1000, InputEvent::CursorMove { x: 195.0, y: 150.0 });
    buddy.tick(1000);
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    buddy.tick(1050);
    assert_eq!(buddy.state().position.x, 105.0);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(2049);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(2050);
    assert_eq!(buddy.state().animation, "celebrate");
}

#[test]
fn idle_timer_runs_at_an_edge_when_held_movement_suppresses_following() {
    let mut project = data(json!([
        movement("ArrowLeft", -1.0, 0.0),
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{"type":"playAnimation","animation":"celebrate"}},
    ]));
    project.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled": true, "stopDistanceDip": 40,
            "bands": [{"minDistanceDip": 0, "speedDipPerSecond": 100, "animation": "walk"}]
        }))
        .unwrap(),
    );
    let mut buddy = Runtime::new(
        validate_parts(project.project, project.character).unwrap(),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 5.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    down(&mut buddy, 0, "ArrowLeft");
    buddy.handle(0, InputEvent::CursorMove { x: 500.0, y: 150.0 });
    buddy.tick(50);
    assert_eq!(buddy.state().position.x, 0.0);
    buddy.tick(60);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(1059);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(1060);
    assert_eq!(buddy.state().animation, "celebrate");

    buddy.handle(
        1070,
        InputEvent::KeyUp {
            code: "ArrowLeft".into(),
        },
    );
    buddy.tick(1080);
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    assert!(buddy.state().position.x > 0.0);
}

#[test]
fn idle_timer_restarts_on_reposition_but_not_when_the_position_is_unchanged() {
    let mut buddy = runtime(json!([
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{"type":"playAnimation","animation":"celebrate"}},
    ]));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };
    let position = Point { x: 400.0, y: 100.0 };
    let size = Point { x: 100.0, y: 100.0 };
    buddy.place(990, position, size, bounds);
    assert_eq!(buddy.state().position, position);
    buddy.tick(1000);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    buddy.place(1500, position, size, bounds);
    buddy.tick(1989);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    buddy.tick(1990);
    assert_eq!(buddy.state().animation, "celebrate");
}

#[test]
fn drop_animation_uses_the_commit_event_even_with_mouse_capture_disabled() {
    let mut buddy = runtime(json!([
        {"id":"hold","trigger":{"type":"drag"},"effect":{"type":"sustainAnimation","animation":"walk"}},
        {"id":"land","trigger":{"type":"dragDropped"},"effect":{"type":"playAnimation","animation":"jump"}},
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click"}},
    ]));
    let mut controls = buddy.controls();
    controls.mouse = false;
    buddy.set_controls(0, controls);
    buddy.handle(10, InputEvent::DragStart);
    assert_eq!(buddy.state().animation, "walk");
    buddy.handle(20, InputEvent::DragEnd);
    assert_eq!(buddy.state().animation, "idle");
    buddy.handle(30, InputEvent::DragStart);
    buddy.handle(40, InputEvent::DragEnd);
    buddy.handle(40, InputEvent::DragDropped);
    assert_eq!(buddy.state().animation, "jump");
    buddy.handle(500, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "click");
}

#[test]
fn cursor_follow_switches_bands_and_stops_without_overshoot() {
    let mut data = data(json!([movement("ArrowLeft", -1.0, 0.0)]));
    data.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled": true, "stopDistanceDip": 40,
            "bands": [
                {"minDistanceDip": 0, "speedDipPerSecond": 100, "animation": "walk"},
                {"minDistanceDip": 180, "speedDipPerSecond": 300, "animation": "typingFast"}
            ]
        }))
        .unwrap(),
    );
    let data = validate_parts(data.project, data.character).unwrap();
    let mut buddy = Runtime::new(
        data,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    buddy.handle(0, InputEvent::CursorMove { x: 500.0, y: 150.0 });
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    assert_eq!(buddy.state().animation, "typingFast");
    for now in (50..=600).step_by(50) {
        buddy.advance(now);
    }
    assert_eq!(buddy.state().position.x, 280.0);
    assert_eq!(buddy.state().animation, "walk");
    for now in (650..=2200).step_by(50) {
        buddy.advance(now);
    }
    assert_eq!(buddy.state().position.x, 410.0);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    down(&mut buddy, 2200, "ArrowLeft");
    buddy.advance(2250);
    assert_eq!(buddy.state().position.x, 405.0);
    assert_eq!(buddy.state().source, AnimationSource::Movement);
    buddy.handle(2250, InputEvent::DragStart);
    buddy.set_native_cursor_follow(
        false,
        Some(Point { x: 900.0, y: 150.0 }),
        Point { x: 0.5, y: 0.5 },
    );
    buddy.handle(
        2300,
        InputEvent::KeyUp {
            code: "ArrowLeft".into(),
        },
    );
    buddy.handle(2300, InputEvent::DragEnd);
    let stopped = buddy.state().position;
    buddy.advance(2350);
    assert_eq!(buddy.state().position, stopped);
}
#[test]
fn cursor_follow_priority_controls_reactions_without_stopping_movement() {
    let mut project = data(json!([
        shot("low", "KeyA", "jump", 49),
        shot("equal", "KeyB", "jump", 50),
        shot("high", "KeyC", "jump", 51),
        {"id":"held-low","trigger":{"type":"whileKeyDown","code":"KeyD"},
         "effect":{"type":"sustainAnimation","animation":"typingFast","priority":49}},
        {"id":"held-high","trigger":{"type":"whileKeyDown","code":"KeyE"},
         "effect":{"type":"sustainAnimation","animation":"typingFast","priority":51}}
    ]));
    project.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled":true, "priority":50, "stopDistanceDip":0,
            "bands":[{"minDistanceDip":0,"speedDipPerSecond":100,"animation":"walk"}]
        }))
        .unwrap(),
    );
    let mut buddy = Runtime::new(
        validate_parts(project.project, project.character).unwrap(),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    buddy.handle(0, InputEvent::CursorMove { x: 950.0, y: 150.0 });
    tap(&mut buddy, 1, "KeyA");
    down(&mut buddy, 2, "KeyD");
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    down(&mut buddy, 3, "KeyE");
    assert_eq!(buddy.state().source, AnimationSource::HeldKey);
    up(&mut buddy, 4, "KeyE");
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    tap(&mut buddy, 5, "KeyB");
    assert_eq!(buddy.state().source, AnimationSource::OneShot);
    let equal = buddy.state();
    tap(&mut buddy, 6, "KeyC");
    assert_ne!(buddy.state().action_instance_id, equal.action_instance_id);
    buddy.advance(56);
    assert!(buddy.state().position.x > equal.position.x);
    for now in (106..=2106).step_by(50) {
        buddy.advance(now);
    }
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
}
fn up(runtime: &mut Runtime, now: u64, code: &str) {
    runtime.handle(now, InputEvent::KeyUp { code: code.into() });
}
fn tap(runtime: &mut Runtime, now: u64, code: &str) {
    down(runtime, now, code);
    up(runtime, now, code);
}
fn pattern(word: &str, timeout: u32) -> Value {
    json!({"id":"secret","trigger":{"type":"keySequence","keyword":word,"layout":"ko-KR-2set","timeoutMs":timeout},"effect":{"type":"playAnimation","animation":"celebrate","priority":95}})
}

#[test]
fn idle_has_no_rust_tick_deadline() {
    let runtime = runtime(json!([]));
    assert_eq!(runtime.state().animation, "idle");
    assert_eq!(runtime.next_deadline_ms(), None);
}

#[test]
fn recorded_shortcuts_match_the_exact_modifier_groups_and_prefer_ties() {
    let mut plain = shot("plain", "KeyC", "click", 60);
    plain["trigger"]["modifiers"] = json!([]);
    let mut copy = shot("copy", "KeyC", "jump", 60);
    copy["trigger"]["modifiers"] = json!(["control"]);
    let mut mac_copy = shot("mac-copy", "KeyC", "celebrate", 60);
    mac_copy["trigger"]["modifiers"] = json!(["meta"]);
    let fallback = shot("fallback", "KeyC", "click", 60);
    let mut runtime = runtime(json!([fallback, plain, copy, mac_copy]));

    tap(&mut runtime, 10, "KeyC");
    assert_eq!(runtime.state().animation, "click");
    runtime.advance(1000);
    down(&mut runtime, 1010, "ControlRight");
    tap(&mut runtime, 1020, "KeyC");
    assert_eq!(runtime.state().animation, "jump");
    up(&mut runtime, 1030, "ControlRight");
    runtime.advance(2000);
    down(&mut runtime, 2010, "MetaLeft");
    tap(&mut runtime, 2020, "KeyC");
    assert_eq!(runtime.state().animation, "celebrate");
    runtime.advance(3000);
    down(&mut runtime, 3010, "ShiftLeft");
    tap(&mut runtime, 3020, "KeyC");
    assert_eq!(runtime.state().animation, "click");
}

#[test]
fn alternate_shortcuts_and_keywords_share_one_event_and_cooldown() {
    let mut copy = shot("copy", "KeyC", "click", 60);
    copy["trigger"]["modifiers"] = json!(["control"]);
    copy["trigger"]["alternatives"] = json!([{"code":"KeyC","modifiers":["meta"]}]);
    copy["effect"]["cooldownMs"] = json!(1000);
    let mut dance = pattern("춤", 5000);
    dance["trigger"]["alternatives"] = json!([
        {"keyword":"dance","layout":"en-US-qwerty"},
        {"keyword":"ance","layout":"en-US-qwerty"}
    ]);
    dance["effect"]["cooldownMs"] = json!(1000);
    let mut runtime = runtime(json!([copy, dance]));

    down(&mut runtime, 10, "ControlLeft");
    tap(&mut runtime, 20, "KeyC");
    up(&mut runtime, 30, "ControlLeft");
    assert_eq!(runtime.state().animation, "click");
    down(&mut runtime, 100, "MetaRight");
    tap(&mut runtime, 110, "KeyC");
    assert_eq!(runtime.performance(110).reactions_started, 1);
    tap(&mut runtime, 1200, "KeyC");
    up(&mut runtime, 1210, "MetaRight");
    assert_eq!(runtime.performance(1210).reactions_started, 2);

    for (offset, code) in ["KeyC", "KeyN", "KeyA"].into_iter().enumerate() {
        tap(&mut runtime, 2000 + offset as u64 * 10, code);
    }
    assert_eq!(runtime.state().animation, "celebrate");
    let input_dance = |runtime: &mut Runtime, at: u64| {
        for (offset, code) in ["KeyD", "KeyA", "KeyN", "KeyC", "KeyE"]
            .into_iter()
            .enumerate()
        {
            tap(runtime, at + offset as u64 * 10, code);
        }
    };
    input_dance(&mut runtime, 2200);
    assert_eq!(runtime.performance(2240).reactions_started, 3);
    input_dance(&mut runtime, 3300);
    let stats = runtime.performance(3340);
    assert_eq!(stats.reactions_started, 4);
    assert_eq!(stats.candidates, 6);
    assert_eq!(stats.ignored_cooldown, 2);
}

#[test]
fn modifier_conditions_are_checked_on_release_and_during_held_actions() {
    let release = json!({
        "id":"release",
        "trigger":{"type":"keyUp","code":"KeyV","modifiers":["meta","shift"]},
        "effect":{"type":"playAnimation","animation":"click","priority":60}
    });
    let held = json!({
        "id":"held",
        "trigger":{"type":"whileKeyDown","code":"KeyC","modifiers":["control"]},
        "effect":{"type":"sustainAnimation","animation":"typing"}
    });
    let mut move_right = movement("ArrowRight", 1.0, 0.0);
    move_right["trigger"]["modifiers"] = json!(["alt"]);
    let mut runtime = runtime(json!([release, held, move_right]));
    runtime.handle(
        0,
        InputEvent::Rearm {
            keys: vec!["ControlLeft".into()],
            buttons: vec![],
        },
    );
    down(&mut runtime, 10, "KeyC");
    assert_eq!(runtime.state().animation, "typing");
    up(&mut runtime, 20, "ControlLeft");
    assert_eq!(runtime.state().animation, "idle");
    down(&mut runtime, 30, "ArrowRight");
    runtime.advance(60);
    assert_eq!(runtime.state().position.x, 100.0);
    down(&mut runtime, 70, "AltRight");
    runtime.advance(100);
    assert_eq!(runtime.state().position.x, 103.0);
    up(&mut runtime, 110, "AltRight");
    down(&mut runtime, 120, "MetaRight");
    down(&mut runtime, 130, "ShiftRight");
    tap(&mut runtime, 140, "KeyV");
    assert_eq!(runtime.state().animation, "click");
    runtime.advance(1000);
    down(&mut runtime, 1010, "KeyV");
    up(&mut runtime, 1020, "MetaRight");
    up(&mut runtime, 1030, "KeyV");
    assert_eq!(runtime.state().animation, "idle");
}

#[test]
fn protected_keyword_keeps_its_original_deadline_through_other_events_and_retrigger() {
    let mut keyword = pattern("ab", 5000);
    keyword["trigger"]["layout"] = json!("en-US-qwerty");
    keyword["effect"]["interruption"] = json!("finish");
    keyword["effect"]["durationMs"] = json!(600);
    let held = json!({
        "id": "held", "trigger": {"type": "whileKeyDown", "code": "KeyH"},
        "effect": {"type": "sustainAnimation", "animation": "typing", "priority": 100}
    });
    let mut runtime = runtime(json!([keyword, shot("click", "KeyC", "click", 100), held]));
    tap(&mut runtime, 10, "KeyA");
    tap(&mut runtime, 20, "KeyB");
    let started = runtime.state().action_instance_id;
    tap(&mut runtime, 100, "KeyC");
    down(&mut runtime, 200, "KeyH");
    tap(&mut runtime, 300, "KeyA");
    tap(&mut runtime, 310, "KeyB");
    runtime.advance(619);
    assert_eq!(runtime.state().animation, "celebrate");
    assert_eq!(runtime.state().action_instance_id, started);
    runtime.advance(620);
    assert_eq!(runtime.state().animation, "typing");
    assert_eq!(runtime.performance(620).reactions_interrupted, 0);
}

#[test]
fn replace_yields_to_lower_priority_shots_and_new_held_events() {
    let mut replaceable = shot("jump", "KeyA", "jump", 90);
    replaceable["effect"]["interruption"] = json!("replace");
    let held = json!({
        "id": "held", "trigger": {"type": "whileKeyDown", "code": "KeyH"},
        "effect": {"type": "sustainAnimation", "animation": "typing"}
    });
    let mut runtime = runtime(json!([
        replaceable,
        shot("click", "KeyC", "click", 10),
        held
    ]));
    tap(&mut runtime, 0, "KeyA");
    tap(&mut runtime, 10, "KeyC");
    assert_eq!(runtime.state().animation, "click");
    tap(&mut runtime, 20, "KeyA");
    down(&mut runtime, 30, "KeyH");
    assert_eq!(runtime.state().animation, "typing");
    up(&mut runtime, 40, "KeyH");
    assert_eq!(runtime.state().animation, "idle");
}

#[test]
fn all_nine_cursor_poses_are_idle_only_unless_an_event_opts_into_mirroring() {
    let names = [
        "upLeft",
        "up",
        "upRight",
        "left",
        "center",
        "right",
        "downLeft",
        "down",
        "downRight",
    ];
    let coordinates = [115.0, 150.0, 185.0];
    for (index, direction) in names.into_iter().enumerate() {
        let idle = json!({
            "id": "look", "trigger": {"type": "cursorMove"},
            "effect": {"type": "faceCursor", "directions": {
                (direction): {"animation": "walk", "mirror": true}
            }}
        });
        let mut follows = shot("follows", "KeyB", "click", 60);
        follows["followCursor"] = json!(true);
        let mut runtime = runtime(json!([idle, shot("jump", "KeyA", "jump", 50), follows]));
        let cursor = InputEvent::CursorMove {
            x: coordinates[index % 3],
            y: coordinates[index / 3],
        };
        runtime.handle(0, cursor.clone());
        assert_eq!(runtime.state().animation, "walk", "{direction}");
        assert!(runtime.state().facing_left, "{direction}");
        tap(&mut runtime, 1, "KeyA");
        runtime.handle(2, InputEvent::CursorMove { x: 100.0, y: 100.0 });
        assert_eq!(runtime.state().animation, "jump");
        assert!(!runtime.state().facing_left);
        tap(&mut runtime, 3, "KeyB");
        assert_eq!(runtime.state().animation, "click");
        assert!(runtime.state().facing_left);
        runtime.handle(4, InputEvent::CursorMove { x: 205.0, y: 100.0 });
        assert!(!runtime.state().facing_left);
        runtime.handle(1000, cursor);
        assert_eq!(runtime.state().animation, "walk");
    }
}

#[test]
fn left_facing_clips_follow_requested_directions_and_respect_explicit_mirroring() {
    let mut reaction = shot("looks", "KeyB", "click", 60);
    reaction["followCursor"] = json!(true);
    let mut data = data(json!([reaction, movement("ArrowRight", 1.0, 0.0)]));
    for name in ["idle", "walk", "click"] {
        data.character
            .animations
            .get_mut(name)
            .unwrap()
            .source_facing = Some(SourceFacing::Left);
    }
    data.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled": true, "stopDistanceDip": 40,
            "bands": [{"minDistanceDip": 0, "speedDipPerSecond": 100, "animation": "walk"}]
        }))
        .unwrap(),
    );
    data.project.idle = Some(
        serde_json::from_value(json!({
            "cursorEnabled": true,
            "directions": {
                "right": {"animation": "walk"},
                "upRight": {"animation": "walk", "mirror": false}
            }
        }))
        .unwrap(),
    );
    let mut buddy = Runtime::new(
        validate_parts(data.project, data.character).unwrap(),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    assert!(!buddy.state().facing_left);
    buddy.handle(0, InputEvent::CursorMove { x: 0.0, y: 150.0 });
    assert_eq!(buddy.state().source, AnimationSource::CursorFollow);
    assert!(!buddy.state().facing_left);
    buddy.handle(0, InputEvent::CursorMove { x: 500.0, y: 150.0 });
    assert!(buddy.state().facing_left);
    tap(&mut buddy, 0, "KeyB");
    assert_eq!(buddy.state().source, AnimationSource::OneShot);
    assert!(buddy.state().facing_left);
    buddy.handle(1, InputEvent::CursorMove { x: 0.0, y: 150.0 });
    assert!(!buddy.state().facing_left);

    buddy.set_native_cursor_follow(false, None, Point { x: 0.5, y: 0.5 });
    buddy.handle(1000, InputEvent::CursorMove { x: 185.0, y: 150.0 });
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    assert_eq!(buddy.state().animation, "walk");
    assert!(buddy.state().facing_left);
    buddy.handle(1000, InputEvent::CursorMove { x: 185.0, y: 110.0 });
    assert!(!buddy.state().facing_left);
    down(&mut buddy, 1000, "ArrowRight");
    buddy.advance(1050);
    assert_eq!(buddy.state().source, AnimationSource::Movement);
    assert!(buddy.state().facing_left);
}

#[test]
fn frame_latency_includes_native_queue_delay_and_keyword_uses_final_key() {
    let mut runtime = runtime(json!([pattern("고양이", 5000)]));
    let codes = ["KeyR", "KeyH", "KeyD", "KeyI", "KeyD", "KeyD", "KeyL"];
    for (i, code) in codes.iter().enumerate() {
        let received = (i as u64) * 20;
        runtime.handle_received(
            received + 70,
            received,
            InputEvent::KeyDown {
                code: (*code).into(),
                repeat: false,
            },
        );
        up(&mut runtime, received + 71, code);
    }
    let state = runtime.state();
    assert_eq!(state.animation, "celebrate");
    runtime.prepare_frame(1, &state, true);
    let ack = FrameAck {
        seq: 1,
        epoch: state.epoch,
        action_instance_id: state.action_instance_id,
        outcome: FrameOutcome::Drawn,
    };
    assert!(runtime.ack_frame(220, &ack, true));
    let stats = runtime.performance(220);
    assert_eq!(stats.candidates, 1);
    assert_eq!(stats.latency_other_fps.p95_ms, Some(100));
    assert_eq!(stats.latency_30_fps.samples, 0);
}

#[test]
fn performance_accounts_for_all_matched_candidates_without_changing_arbitration() {
    let mut first = shot("first", "KeyA", "click", 50);
    first["effect"]["retrigger"] = json!("ignore");
    let mut wildcard = shot("wildcard", "*", "jump", 20);
    wildcard["effect"]["cooldownMs"] = json!(1000);
    let mut runtime = runtime(json!([first, wildcard]));
    tap(&mut runtime, 0, "KeyB"); // wildcard starts, then first interrupts.
    tap(&mut runtime, 10, "KeyA"); // wildcard ignored by cooldown.
    tap(&mut runtime, 20, "KeyA"); // same reaction ignored by retrigger.
    tap(&mut runtime, 1020, "KeyA"); // both eligible, one wins.
    tap(&mut runtime, 1030, "KeyC"); // wildcard loses to current priority.
    let stats = runtime.performance(1040);
    assert_eq!(stats.candidates, 8);
    assert_eq!(stats.ignored_cooldown, 2);
    assert_eq!(stats.ignored_retrigger, 1);
    assert_eq!(stats.suppressed_same_input, 1);
    assert_eq!(stats.ignored_priority, 1);
    assert_eq!(stats.reactions_started, 3);
    assert_eq!(
        stats.candidates,
        stats.ignored_cooldown
            + stats.ignored_retrigger
            + stats.suppressed_same_input
            + stats.ignored_priority
            + stats.reactions_started
    );
    assert_eq!(stats.reactions_interrupted, 1);
    assert_eq!(stats.ended_before_snapshot, 2);
}
#[test]
fn rust_ends_one_shot_without_renderer_ack() {
    let mut runtime = runtime(json!([shot("jump", "Space", "jump", 80)]));
    down(&mut runtime, 0, "Space");
    assert_eq!(runtime.state().animation, "jump");
    runtime.advance(333);
    assert_eq!(runtime.state().animation, "jump");
    runtime.advance(334);
    assert_eq!(runtime.state().animation, "idle");
    assert_eq!(runtime.state().animation_elapsed_ms, 0.0);
}
#[test]
fn higher_priority_interrupts_and_interrupted_shot_never_resumes() {
    let mut runtime = runtime(json!([
        shot("click", "KeyA", "click", 30),
        shot("jump", "Space", "jump", 80)
    ]));
    down(&mut runtime, 0, "KeyA");
    down(&mut runtime, 50, "Space");
    assert_eq!(runtime.state().animation, "jump");
    runtime.advance(384);
    assert_eq!(runtime.state().animation, "idle");
}
#[test]
fn same_priority_uses_definition_order_against_current_shot() {
    let mut runtime = runtime(json!([
        shot("first", "KeyB", "click", 50),
        shot("second", "KeyA", "jump", 50)
    ]));
    down(&mut runtime, 0, "KeyB");
    down(&mut runtime, 10, "KeyA");
    assert_eq!(runtime.state().animation, "click");
    runtime.advance(200);
    down(&mut runtime, 210, "KeyA");
    down(&mut runtime, 220, "KeyB");
    assert_eq!(runtime.state().animation, "click");
}
#[test]
fn rejected_input_does_not_consume_cooldown() {
    let mut rejected = shot("low", "KeyA", "click", 30);
    rejected["effect"]["cooldownMs"] = 10000.into();
    let mut runtime = runtime(json!([rejected, shot("jump", "Space", "jump", 80)]));
    down(&mut runtime, 0, "Space");
    down(&mut runtime, 10, "KeyA");
    down(&mut runtime, 350, "KeyA");
    assert_eq!(runtime.state().animation, "click");
}
#[test]
fn restart_changes_instance_and_ignore_does_not() {
    for (retrigger, changed) in [("restart", true), ("ignore", false)] {
        let mut definition = shot("jump", "Space", "jump", 80);
        definition["effect"]["retrigger"] = retrigger.into();
        let mut runtime = runtime(json!([definition]));
        down(&mut runtime, 0, "Space");
        let instance = runtime.state().action_instance_id;
        down(&mut runtime, 100, "Space");
        assert_eq!(instance != runtime.state().action_instance_id, changed);
    }
}
#[test]
fn repeat_needs_opt_in_and_cannot_seed_held_after_reset() {
    let mut runtime = runtime(json!([shot("jump", "Space", "jump", 80)]));
    down(&mut runtime, 0, "Space");
    let instance = runtime.state().action_instance_id;
    runtime.handle(
        20,
        InputEvent::KeyDown {
            code: "Space".into(),
            repeat: true,
        },
    );
    assert_eq!(instance, runtime.state().action_instance_id);
    runtime.reset(30);
    runtime.handle(
        40,
        InputEvent::KeyDown {
            code: "Space".into(),
            repeat: true,
        },
    );
    assert_eq!(runtime.state().animation, "idle");
    up(&mut runtime, 50, "Space");
    down(&mut runtime, 60, "Space");
    assert_eq!(runtime.state().animation, "jump");
}
#[test]
fn diagonal_is_normalized_and_opposite_keys_cancel() {
    let mut runtime = runtime(json!([
        movement("ArrowRight", 1.0, 0.0),
        movement("ArrowDown", 0.0, 1.0),
        movement("ArrowLeft", -1.0, 0.0)
    ]));
    down(&mut runtime, 0, "ArrowRight");
    down(&mut runtime, 0, "ArrowDown");
    runtime.advance(50);
    let position = runtime.state().position;
    assert!(((position.x - 100.0).hypot(position.y - 100.0) - 5.0).abs() < 1e-8);
    down(&mut runtime, 50, "ArrowLeft");
    up(&mut runtime, 50, "ArrowDown");
    let old = runtime.state().position;
    runtime.advance(100);
    assert_eq!(runtime.state().position, old);
    assert_eq!(runtime.state().animation, "idle");
}
#[test]
fn long_delta_does_not_teleport_and_bounds_stop_walk() {
    let mut runtime = runtime(json!([movement("ArrowRight", 1.0, 0.0)]));
    down(&mut runtime, 0, "ArrowRight");
    runtime.advance(10000);
    assert_eq!(runtime.state().position.x, 105.0);
    runtime.place(
        10000,
        Point { x: 900.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
    );
    runtime.advance(10050);
    assert_eq!(runtime.state().position.x, 900.0);
    assert_eq!(runtime.state().animation, "idle");
}
#[test]
fn movement_continues_during_reaction_and_returns_to_walk() {
    let mut runtime = runtime(json!([
        movement("ArrowRight", 1.0, 0.0),
        shot("jump", "Space", "jump", 80)
    ]));
    down(&mut runtime, 0, "ArrowRight");
    runtime.advance(20);
    assert_eq!(runtime.state().animation, "walk");
    down(&mut runtime, 20, "Space");
    runtime.advance(70);
    assert_eq!(runtime.state().animation, "jump");
    assert!(runtime.state().position.x > 102.0);
    runtime.advance(354);
    assert_eq!(runtime.state().animation, "walk");
}
#[test]
fn pause_clears_held_and_resume_requires_new_press() {
    let mut runtime = runtime(json!([movement("ArrowRight", 1.0, 0.0)]));
    down(&mut runtime, 0, "ArrowRight");
    let mut controls = runtime.controls();
    controls.active = false;
    runtime.set_controls(20, controls);
    let position = runtime.state().position;
    runtime.advance(500);
    assert_eq!(runtime.state().position, position);
    controls.active = true;
    runtime.set_controls(500, controls);
    runtime.handle(
        510,
        InputEvent::KeyDown {
            code: "ArrowRight".into(),
            repeat: true,
        },
    );
    runtime.advance(550);
    assert_eq!(runtime.state().position, position);
    up(&mut runtime, 560, "ArrowRight");
    down(&mut runtime, 570, "ArrowRight");
    runtime.advance(600);
    assert!(runtime.state().position.x > position.x);
}
#[test]
fn typing_rate_stabilizes_and_returns_idle_at_the_configured_short_timeout() {
    let mut runtime = runtime(json!([
        {"id":"slow","trigger":{"type":"typingRate","minKps":0.5,"maxKps":3.0},"effect":{"type":"sustainAnimation","animation":"typing"}},
        {"id":"fast","trigger":{"type":"typingRate","minKps":3.0},"effect":{"type":"sustainAnimation","animation":"typingFast"}}
    ]));
    tap(&mut runtime, 0, "KeyA");
    runtime.advance(99);
    assert_eq!(runtime.state().animation, "idle");
    runtime.advance(100);
    assert_eq!(runtime.state().animation, "typing");
    for time in [110, 120, 130, 140, 150] {
        tap(&mut runtime, time, "KeyA");
    }
    runtime.advance(200);
    runtime.advance(299);
    assert_eq!(runtime.state().animation, "typing");
    runtime.advance(300);
    assert_eq!(runtime.state().animation, "typingFast");
    runtime.advance(399);
    assert_eq!(runtime.state().animation, "typingFast");
    runtime.advance(400);
    assert_eq!(runtime.state().animation, "idle");
    assert_eq!(runtime.next_deadline_ms(), None);
}

#[test]
fn keyword_start_clears_active_and_pending_typing_rate() {
    for (second_key_at, rate_active) in [(80, false), (120, true)] {
        let mut keyword = pattern("mm", 5000);
        keyword["effect"]["durationMs"] = json!(80);
        let mut buddy = runtime(json!([
            {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}},
            keyword,
        ]));

        tap(&mut buddy, 0, "KeyM");
        buddy.advance(second_key_at);
        assert_eq!(buddy.state().typing_band_id.is_some(), rate_active);
        tap(&mut buddy, second_key_at, "KeyM");
        assert_eq!(buddy.displayed_binding_id(), Some("secret"));
        assert_eq!(buddy.state().typing_band_id, None);

        buddy.advance(second_key_at + 80);
        assert_eq!(buddy.state().source, AnimationSource::Idle);
        buddy.advance(second_key_at + 150);
        assert_eq!(buddy.state().source, AnimationSource::Idle);
    }
}

#[test]
fn typing_rate_counts_new_input_during_keyword_playback() {
    let mut keyword = pattern("mm", 5000);
    keyword["effect"]["durationMs"] = json!(320);
    let mut buddy = runtime(json!([
        {"id":"typing","trigger":{"type":"typingRate","minKps":1.0},"effect":{"type":"sustainAnimation","animation":"typing"}},
        keyword,
    ]));

    tap(&mut buddy, 0, "KeyM");
    tap(&mut buddy, 80, "KeyM");
    tap(&mut buddy, 90, "KeyA");
    buddy.advance(140);
    buddy.advance(240);
    // A single new press is below 1 KPS in the default two-second window.
    assert_eq!(buddy.state().typing_band_id, None);
    tap(&mut buddy, 250, "KeyB");
    buddy.advance(290);
    buddy.advance(390);
    assert_eq!(buddy.state().typing_band_id.as_deref(), Some("typing"));
    assert_eq!(buddy.displayed_binding_id(), Some("secret"));
    buddy.advance(400);
    assert_eq!(buddy.state().source, AnimationSource::TypingRate);
}

#[test]
fn keyword_blocked_by_cooldown_preserves_typing_rate() {
    let mut keyword = pattern("mm", 5000);
    keyword["effect"]["durationMs"] = json!(80);
    keyword["effect"]["cooldownMs"] = json!(1000);
    let mut buddy = runtime(json!([
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}},
        keyword,
    ]));

    tap(&mut buddy, 0, "KeyM");
    tap(&mut buddy, 80, "KeyM");
    tap(&mut buddy, 350, "KeyA");
    buddy.advance(450);
    let typing = buddy.state();
    assert_eq!(typing.source, AnimationSource::TypingRate);
    tap(&mut buddy, 460, "KeyM");
    tap(&mut buddy, 470, "KeyM");

    assert_eq!(buddy.performance(470).ignored_cooldown, 1);
    assert_eq!(buddy.state().action_instance_id, typing.action_instance_id);
    buddy.advance(719);
    assert_eq!(buddy.state().source, AnimationSource::TypingRate);
    buddy.advance(720);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
}

#[test]
fn keyword_blocked_by_priority_preserves_typing_rate() {
    let mut buddy = runtime(json!([
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing","priority":100}},
        pattern("mm", 5000),
    ]));

    tap(&mut buddy, 0, "KeyA");
    buddy.advance(100);
    let typing = buddy.state();
    assert_eq!(typing.source, AnimationSource::TypingRate);
    tap(&mut buddy, 110, "KeyM");
    tap(&mut buddy, 120, "KeyM");

    assert_eq!(buddy.performance(120).ignored_priority, 1);
    assert_eq!(buddy.state().action_instance_id, typing.action_instance_id);
    buddy.advance(369);
    assert_eq!(buddy.state().source, AnimationSource::TypingRate);
    buddy.advance(370);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
}

#[test]
fn typing_stopped_uses_its_own_deadline_and_a_key_at_that_time_continues_the_burst() {
    let mut buddy = runtime(json!([
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}},
        typing_stop(700),
    ]));
    typing_burst(&mut buddy, 0);
    buddy.tick(2125);
    assert_eq!(buddy.state().source, AnimationSource::TypingRate);
    buddy.tick(2250);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    assert_eq!(buddy.next_deadline_ms(), Some(2700));

    tap(&mut buddy, 2700, "KeyB");
    buddy.tick(2700);
    assert_ne!(buddy.displayed_binding_id(), Some("finished-typing"));
    buddy.tick(3399);
    assert_eq!(buddy.next_deadline_ms(), Some(3400));
    buddy.tick(3400);
    assert_eq!(buddy.displayed_binding_id(), Some("finished-typing"));
    assert_eq!(buddy.state().animation, "jump");
    buddy.tick(3500);
    buddy.tick(4500);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    assert_eq!(buddy.performance(4500).reactions_started, 1);
}

fn typing_stop(pause_ms: u32) -> Value {
    json!({
        "id":"finished-typing","trigger":{"type":"typingStopped","minTypingSeconds":2,
        "minKeys":5,"pauseMs":pause_ms,"minIntervalSeconds":10},
        "effect":{"type":"playAnimation","animation":"jump","durationMs":100,
        "variation":{"mode":"cycle","alternatives":["click"]}}
    })
}

fn with_typing_transitions(bindings: Value) -> Runtime {
    let mut d = data(bindings);
    d.project.defaults.timing.rate_stability_ms = 0;
    d.project.defaults.timing.idle_timeout_ms = 1200;
    for (id, target) in [("typing", "lowerHands"), ("typingFast", "restGlass")] {
        let clip = serde_json::from_value(json!({
            "frames":[1,0,2,3,0], "fps":20, "loop":false
        }))
        .unwrap();
        d.character.animations.insert(target.into(), clip);
        d.character.animations.get_mut(id).unwrap().exit_transition = Some(ExitTransition {
            animation: target.into(),
            mode: ExitTransitionMode::PerFrame,
        });
    }
    let validated = validate_parts(d.project, d.character).unwrap();
    with_project(validated)
}

#[test]
fn legacy_typing_transition_loads_as_an_explicit_exit_transition() {
    let clip: Animation = serde_json::from_value(json!({
        "frames":[0], "loop":true,
        "typingTransition":{"animation":"lowerHands","mode":"perFrame"}
    }))
    .unwrap();
    let saved = serde_json::to_value(clip).unwrap();
    assert_eq!(
        saved["exitTransition"],
        json!({"animation":"lowerHands","mode":"perFrame"})
    );
    assert!(saved.get("typingTransition").is_none());
}

#[test]
fn completed_click_uses_last_pose_and_a_new_click_interrupts_the_exit() {
    let mut d = data(json!([
        {"id":"click","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click"}}
    ]));
    d.character.animations.insert(
        "settle".into(),
        serde_json::from_value(json!({"frames":[1,0,2,3,0],"fps":20,"loop":false})).unwrap(),
    );
    d.character
        .animations
        .get_mut("click")
        .unwrap()
        .exit_transition = Some(ExitTransition {
        animation: "settle".into(),
        mode: ExitTransitionMode::PerFrame,
    });
    let mut r = with_project(validate_parts(d.project, d.character).unwrap());
    r.set_controls(
        0,
        Controls {
            keyboard: false,
            ..r.controls()
        },
    );
    r.handle(0, InputEvent::BuddyClick);
    r.tick(166);
    assert_eq!(r.state().animation, "click");
    r.tick(167);
    assert_eq!(r.state().animation, "idle");
    let path = r.state().transition.unwrap();
    assert_eq!((path.offset_ms, path.duration_ms), (100., 150.));
    r.handle(200, InputEvent::BuddyClick);
    assert_eq!(r.state().animation, "click");
    assert!(r.state().transition.is_none());
    r.reset(201);
    assert!(r.state().transition.is_none());
}

#[test]
fn held_key_and_drag_exit_on_release_including_native_capture_resume() {
    let mut d = data(json!([
        {"id":"held","trigger":{"type":"whileKeyDown","code":"KeyB"},"effect":{"type":"sustainAnimation","animation":"typing"}},
        {"id":"drag","trigger":{"type":"drag"},"effect":{"type":"sustainAnimation","animation":"walk"}}
    ]));
    for name in ["typing", "walk"] {
        d.character
            .animations
            .get_mut(name)
            .unwrap()
            .exit_transition = Some(ExitTransition {
            animation: "click".into(),
            mode: ExitTransitionMode::Whole,
        });
    }
    let mut r = with_project(validate_parts(d.project, d.character).unwrap());
    down(&mut r, 0, "KeyB");
    up(&mut r, 100, "KeyB");
    assert_eq!(r.state().transition.unwrap().animation, "click");
    r.handle(120, InputEvent::DragStart);
    assert!(r.state().transition.is_none());
    r.handle(420, InputEvent::DragEnd);
    assert_eq!(r.state().transition.unwrap().animation, "click");
    let enabled = r.controls();
    r.set_controls(
        600,
        Controls {
            active: false,
            keyboard: false,
            mouse: false,
            ..enabled
        },
    );
    r.handle(610, InputEvent::DragStart);
    r.set_controls(
        900,
        Controls {
            keyboard: false,
            mouse: false,
            ..enabled
        },
    );
    r.handle(900, InputEvent::DragEnd);
    let release = r.state();
    assert_eq!(release.transition.unwrap().animation, "click");
    r.set_controls(935, enabled);
    r.handle(
        940,
        InputEvent::Rearm {
            keys: vec![],
            buttons: vec![],
        },
    );
    assert_eq!(r.state().action_instance_id, release.action_instance_id);
    assert_eq!(r.state().animation_elapsed_ms, 40.);
    assert_eq!(r.state().transition.unwrap().animation, "click");
}

#[test]
fn timer_plays_immediately_and_exits_after_the_configured_duration() {
    let mut d = data(json!([
        {"id":"timer","trigger":{"type":"timerCompleted","phase":"countdown"},
         "effect":{"type":"playAnimation","animation":"jump","durationMs":550}}
    ]));
    d.project.timer = Some(TimerDefaults {
        enabled: true,
        ..Default::default()
    });
    d.character
        .animations
        .get_mut("jump")
        .unwrap()
        .exit_transition = Some(ExitTransition {
        animation: "click".into(),
        mode: ExitTransitionMode::Whole,
    });
    let mut r = with_project(validate_parts(d.project, d.character).unwrap());
    r.handle(
        0,
        InputEvent::TimerCompleted {
            phase: TimerCompletion::Countdown,
        },
    );
    r.tick(0);
    assert_eq!(r.state().animation, "jump");
    assert!(r.state().transition.is_none());
    r.tick(549);
    assert_eq!(r.state().animation, "jump");
    r.tick(550);
    assert_eq!(r.state().transition.unwrap().animation, "click");
}

#[test]
fn exit_transition_uses_only_the_selected_clip_and_can_be_cleared() {
    let mut d = data(json!([
        {"id":"slow","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}}
    ]));
    d.project.defaults.timing.rate_stability_ms = 0;
    d.project.defaults.timing.idle_timeout_ms = 500;
    d.character.animations.insert(
        "typing-return".into(),
        serde_json::from_value(json!({"frames":[1,0,2,0],"fps":20,"loop":false})).unwrap(),
    );
    for enabled in [false, true, false] {
        d.character
            .animations
            .get_mut("typing")
            .unwrap()
            .exit_transition = enabled.then(|| ExitTransition {
            animation: "click".into(),
            mode: ExitTransitionMode::Whole,
        });
        let mut r = with_project(validate_parts(d.project.clone(), d.character.clone()).unwrap());
        tap(&mut r, 0, "KeyA");
        r.tick(0);
        assert_eq!(r.state().animation, "typing");
        r.tick(500);
        let path = r.state().transition;
        assert_eq!(path.is_some(), enabled);
        if let Some(path) = path {
            assert_eq!(path.animation, "click");
            assert_eq!(path.offset_ms, 0.);
            assert!((path.duration_ms - 2000. / 12.).abs() < 0.001);
        }
    }
}

#[test]
fn invalid_exit_transition_targets_and_segments_are_rejected() {
    let mut d = data(json!([]));
    d.character.animations.insert(
        "long".into(),
        serde_json::from_value(json!({"frames":[0,1],"fps":2,"loop":false})).unwrap(),
    );
    for (source, target, mode) in [
        ("typing", "missing", ExitTransitionMode::Whole),
        ("typing", "typingFast", ExitTransitionMode::Whole),
        ("click", "click", ExitTransitionMode::Whole),
        ("typing", "long", ExitTransitionMode::Whole),
        ("typing", "click", ExitTransitionMode::PerFrame),
    ] {
        let mut character = d.character.clone();
        character
            .animations
            .get_mut(source)
            .unwrap()
            .exit_transition = Some(ExitTransition {
            animation: target.into(),
            mode,
        });
        assert!(validate_parts(d.project.clone(), character)
            .unwrap_err()
            .to_string()
            .contains("exitTransition"));
    }
}

#[test]
fn transition_selects_outgoing_pose_and_retargets_without_restarting() {
    let mut r = with_typing_transitions(json!([
        {"id":"slow","trigger":{"type":"typingRate","minKps":0.5,"maxKps":1},"effect":{"type":"sustainAnimation","animation":"typing"}},
        {"id":"fast","trigger":{"type":"typingRate","minKps":1},"effect":{"type":"sustainAnimation","animation":"typingFast"}},
        {"id":"click","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click"}}
    ]));
    tap(&mut r, 0, "KeyA");
    r.tick(0);
    assert_eq!(r.state().animation, "typing");
    assert!(r.state().transition.is_none());
    // After several loops, the second pose has a 150 ms return sequence.
    tap(&mut r, 1100, "KeyB");
    r.tick(1150);
    assert_eq!(r.state().animation, "typingFast");
    let path = r.state().transition.unwrap();
    assert_eq!(path.animation, "lowerHands");
    assert_eq!((path.offset_ms, path.duration_ms), (100., 150.));
    r.tick(2000);
    assert_eq!(r.state().animation, "typing");
    assert_eq!(r.state().transition.unwrap().animation, "restGlass");
    tap(&mut r, 2010, "KeyC");
    r.tick(2050);
    assert_eq!(r.state().animation, "typingFast");
    let continued = r.state().transition.unwrap();
    assert_eq!(continued.animation, "restGlass");
    assert_eq!(continued.duration_ms, 50.);
    r.handle(2060, InputEvent::BuddyClick);
    assert_eq!(r.state().animation, "click");
    assert!(r.state().transition.is_none());
}

#[test]
fn transition_does_not_shorten_the_stop_reaction() {
    let mut r = with_typing_transitions(json!([
        typing_stop(1100),
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}}
    ]));
    typing_burst(&mut r, 0);
    r.tick(3100);
    let path = r.state().transition.unwrap();
    assert_eq!(r.state().animation, "jump");
    let end = 3100 + path.duration_ms as u64 + 100;
    r.tick(end - 1);
    assert_eq!(r.state().animation, "jump");
    r.tick(end);
    assert_eq!(r.state().animation, "idle");
    assert!(r.state().transition.is_none());
}

fn typing_burst(buddy: &mut Runtime, start: u64) {
    for offset in [0, 500, 1000, 1500, 2000] {
        tap(buddy, start + offset, "KeyA");
    }
}

#[test]
fn typing_stopped_ignores_short_bursts_navigation_shortcuts_and_repeats() {
    let mut buddy = runtime(json!([typing_stop(1200)]));
    for time in [0, 50, 100, 150, 200] {
        tap(&mut buddy, time, "KeyA");
    }
    buddy.tick(1400);
    assert_eq!(buddy.performance(1400).reactions_started, 0);
    tap(&mut buddy, 2000, "KeyA");
    tap(&mut buddy, 2500, "ArrowLeft");
    down(&mut buddy, 2750, "MetaLeft");
    tap(&mut buddy, 2750, "KeyC");
    up(&mut buddy, 2750, "MetaLeft");
    down(&mut buddy, 3000, "KeyA");
    buddy.handle(
        3500,
        InputEvent::KeyDown {
            code: "KeyA".into(),
            repeat: true,
        },
    );
    up(&mut buddy, 3500, "KeyA");
    tap(&mut buddy, 4000, "KeyA");
    buddy.tick(5200);
    assert_eq!(buddy.performance(5200).reactions_started, 0);
}

#[test]
fn typing_stopped_allows_zero_interval_and_honors_short_intervals() {
    for (interval, second_start, expected) in
        [(0, 2800, "click"), (3, 2999, "idle"), (3, 3000, "click")]
    {
        let mut event = typing_stop(700);
        event["trigger"]["minIntervalSeconds"] = interval.into();
        let mut buddy = runtime(json!([event]));
        typing_burst(&mut buddy, 0);
        buddy.tick(2700);
        assert_eq!(buddy.state().animation, "jump");
        typing_burst(&mut buddy, second_start);
        buddy.tick(second_start + 2700);
        assert_eq!(buddy.state().animation, expected);
    }
}

#[test]
fn typing_stopped_discards_ended_bursts_and_uses_real_starts_for_interval_and_motion_order() {
    let mut buddy = runtime(json!([typing_stop(700)]));
    typing_burst(&mut buddy, 0);
    buddy.tick(2700);
    assert_eq!(buddy.state().animation, "jump");

    buddy.handle(3000, InputEvent::Reset);
    typing_burst(&mut buddy, 4000);
    buddy.tick(6700);
    typing_burst(&mut buddy, 9999);
    // The deadline fell inside the interval even though the worker wakes later.
    buddy.tick(12701);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    typing_burst(&mut buddy, 12702);
    buddy.tick(15402);
    assert_eq!(buddy.state().animation, "click");
}

#[test]
fn typing_stopped_yields_to_clicks_and_wins_over_an_idle_reaction_at_the_same_time() {
    let mut buddy = runtime(json!([
        typing_stop(1250),
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing"}},
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{"type":"playAnimation","animation":"celebrate","priority":100}},
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click","priority":0}},
    ]));
    typing_burst(&mut buddy, 0);
    buddy.tick(2125);
    buddy.tick(2250);
    buddy.handle(3250, InputEvent::BuddyClick);
    buddy.tick(3250);
    assert_eq!(buddy.displayed_binding_id(), Some("tap"));
    buddy.tick(3417);

    typing_burst(&mut buddy, 4000);
    buddy.tick(6125);
    buddy.tick(6250);
    buddy.tick(7250);
    assert_eq!(buddy.displayed_binding_id(), Some("finished-typing"));
    assert_eq!(buddy.state().animation, "jump");
    buddy.handle(7251, InputEvent::BuddyClick);
    assert_eq!(buddy.displayed_binding_id(), Some("tap"));
}

#[test]
fn typing_stopped_clears_partial_input_when_hidden_or_rearmed_and_ignores_stale_deadlines() {
    let mut buddy = runtime(json!([typing_stop(700)]));
    typing_burst(&mut buddy, 0);
    buddy.handle(2100, InputEvent::OverlayVisibility { visible: false });
    buddy.handle(2600, InputEvent::OverlayVisibility { visible: true });
    buddy.tick(2700);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    typing_burst(&mut buddy, 4000);
    buddy.handle(
        6100,
        InputEvent::Rearm {
            keys: vec![],
            buttons: vec![],
        },
    );
    buddy.tick(6700);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    typing_burst(&mut buddy, 8000);
    buddy.tick(12000);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    assert_eq!(buddy.performance(12000).reactions_started, 0);
}

#[test]
fn modifiers_and_os_repeat_do_not_increase_rate() {
    let mut runtime = runtime(
        json!([{"id":"typing","trigger":{"type":"typingRate","minKps":1.0},"effect":{"type":"sustainAnimation","animation":"typing"}}]),
    );
    down(&mut runtime, 0, "ShiftLeft");
    down(&mut runtime, 0, "KeyA");
    for time in [10, 20, 30, 40] {
        runtime.handle(
            time,
            InputEvent::KeyDown {
                code: "KeyA".into(),
                repeat: true,
            },
        );
    }
    runtime.advance(300);
    assert_eq!(runtime.state().animation, "idle");
}
#[test]
fn korean_sequence_and_specific_final_key_compete_once() {
    let mut runtime = runtime(json!([
        shot("letter", "KeyL", "click", 30),
        pattern("고양이", 5000),
        shot("wildcard", "*", "jump", 20)
    ]));
    for (index, letter) in "rhdiddl".chars().enumerate() {
        tap(
            &mut runtime,
            index as u64 * 20,
            &format!("Key{}", letter.to_ascii_uppercase()),
        );
    }
    assert_eq!(runtime.state().animation, "celebrate");
}
#[test]
fn sequence_shift_timeout_editing_and_shortcuts_are_enforced() {
    for reset in ["Backspace", "ControlLeft", "Unknown"] {
        let mut runtime = runtime(json!([pattern("고", 500)]));
        tap(&mut runtime, 0, "KeyR");
        tap(&mut runtime, 10, reset);
        tap(&mut runtime, 20, "KeyH");
        assert_ne!(runtime.state().animation, "celebrate");
    }
    let mut runtime = runtime(json!([pattern("고", 500)]));
    tap(&mut runtime, 0, "KeyR");
    tap(&mut runtime, 501, "KeyH");
    assert_ne!(runtime.state().animation, "celebrate");
    tap(&mut runtime, 600, "KeyR");
    down(&mut runtime, 610, "ShiftLeft");
    tap(&mut runtime, 620, "KeyH");
    assert_ne!(runtime.state().animation, "celebrate");
}
#[test]
fn shifted_korean_and_overlapping_patterns_work() {
    let mut runtime = runtime(json!([pattern("까", 5000)]));
    down(&mut runtime, 0, "ShiftRight");
    tap(&mut runtime, 1, "KeyR");
    up(&mut runtime, 2, "ShiftRight");
    tap(&mut runtime, 3, "KeyK");
    assert_eq!(runtime.state().animation, "celebrate");
    let mut runtime = Runtime::new(
        data(json!([pattern("aba", 5000)])),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point::default(),
        Point { x: 100.0, y: 100.0 },
    );
    for (i, key) in ["KeyA", "KeyB", "KeyA"].iter().enumerate() {
        tap(&mut runtime, i as u64 * 10, key);
    }
    let instance = runtime.state().action_instance_id;
    tap(&mut runtime, 30, "KeyB");
    tap(&mut runtime, 40, "KeyA");
    assert!(runtime.state().action_instance_id > instance);
}
#[test]
fn reset_clears_sequence_and_rate_without_exposing_input_in_state() {
    let mut runtime = runtime(json!([pattern("고", 5000)]));
    tap(&mut runtime, 0, "KeyR");
    runtime.reset(10);
    tap(&mut runtime, 20, "KeyH");
    assert_eq!(runtime.state().animation, "idle");
    let state = serde_json::to_value(runtime.state()).unwrap();
    assert!(
        state.get("held").is_none()
            && state.get("keyword").is_none()
            && state.get("inputHistory").is_none()
    );
}

#[test]
fn native_rearm_suppresses_existing_presses_but_accepts_the_first_new_press() {
    let mut runtime = runtime(json!([
        movement("ArrowRight", 1.0, 0.0),
        shot("jump", "Space", "jump", 80)
    ]));
    down(&mut runtime, 0, "Space");
    let mut controls = runtime.controls();
    controls.active = false;
    runtime.set_controls(10, controls);
    // Space was released while the native adapter was stopped. ArrowRight is
    // still physically down at resume; neither history nor held is restored.
    controls.active = true;
    runtime.set_controls(20, controls);
    runtime.handle(
        20,
        InputEvent::Rearm {
            keys: vec!["ArrowRight".into()],
            buttons: vec![],
        },
    );
    down(&mut runtime, 21, "ArrowRight");
    runtime.advance(70);
    assert_eq!(runtime.state().position.x, 100.0);
    down(&mut runtime, 71, "Space");
    assert_eq!(runtime.state().animation, "jump");
    up(&mut runtime, 72, "ArrowRight");
    down(&mut runtime, 73, "ArrowRight");
    runtime.advance(100);
    assert!(runtime.state().position.x > 100.0);
}

#[test]
fn keyboard_suspension_keeps_mouse_reactions_and_rearm_suppresses_old_button_release() {
    let mut runtime = runtime(json!([
        {"id":"click","trigger":{"type":"mouseDown","button":"primary"},"effect":{"type":"playAnimation","animation":"click"}},
        {"id":"release","trigger":{"type":"mouseUp","button":"primary"},"effect":{"type":"playAnimation","animation":"jump"}}
    ]));
    let mut controls = runtime.controls();
    controls.keyboard = false;
    runtime.set_controls(0, controls);
    runtime.handle(
        0,
        InputEvent::Rearm {
            keys: vec![],
            buttons: vec![buddy_project::MouseButton::Primary],
        },
    );
    runtime.handle(
        1,
        InputEvent::MouseUp {
            button: buddy_project::MouseButton::Primary,
        },
    );
    assert_eq!(runtime.state().animation, "idle");
    runtime.handle(
        2,
        InputEvent::MouseDown {
            button: buddy_project::MouseButton::Primary,
        },
    );
    assert_eq!(runtime.state().animation, "click");
}

#[test]
fn modifiers_held_at_capture_start_keep_their_sequence_meaning_without_triggering_actions() {
    let mut shifted = runtime(json!([pattern("까", 5000)]));
    shifted.handle(
        0,
        InputEvent::Rearm {
            keys: vec!["ShiftLeft".into()],
            buttons: vec![],
        },
    );
    tap(&mut shifted, 1, "KeyR");
    up(&mut shifted, 2, "ShiftLeft");
    tap(&mut shifted, 3, "KeyK");
    assert_eq!(shifted.state().animation, "celebrate");
    let mut shortcut = runtime(json!([pattern("고", 5000)]));
    shortcut.handle(
        0,
        InputEvent::Rearm {
            keys: vec!["ControlLeft".into()],
            buttons: vec![],
        },
    );
    tap(&mut shortcut, 1, "KeyR");
    tap(&mut shortcut, 2, "KeyH");
    assert_eq!(shortcut.state().animation, "idle");
    up(&mut shortcut, 3, "ControlLeft");
    tap(&mut shortcut, 4, "KeyR");
    tap(&mut shortcut, 5, "KeyH");
    assert_eq!(shortcut.state().animation, "celebrate");
}

#[test]
fn typing_aggregation_is_bounded_even_without_rate_bindings_and_reports_only_counters() {
    let mut runtime = runtime(json!([]));
    for _ in 0..2001 {
        tap(&mut runtime, 0, "KeyA");
    }
    assert_eq!(runtime.diagnostics().rate_overflow_resets, 1);
    runtime.reset(1);
    let diagnostics = serde_json::to_value(runtime.diagnostics()).unwrap();
    assert_eq!(diagnostics["epochResets"], 1);
    assert_eq!(diagnostics.as_object().unwrap().len(), 2);
    runtime.advance(2000);
    assert_eq!(runtime.next_deadline_ms(), None);
}

#[test]
fn grouped_pointer_inputs_share_cooldown_and_keep_legacy_wheel_matching() {
    let mut runtime = runtime(json!([
        {"id":"mixed","trigger":{"type":"mouseInput","inputs":[
            {"type":"mouseDown","button":"middle"},
            {"type":"wheel","direction":"up"},
            {"type":"buddyClick"}
        ]},"effect":{"type":"playAnimation","animation":"jump","cooldownMs":1000}},
        {"id":"legacy","trigger":{"type":"wheel","direction":"down"},
            "effect":{"type":"playAnimation","animation":"click"}}
    ]));
    runtime.handle(
        100,
        InputEvent::MouseDown {
            button: MouseButton::Middle,
        },
    );
    let first = runtime.state().action_instance_id;
    assert_eq!(runtime.state().animation, "jump");
    runtime.handle(
        200,
        InputEvent::Wheel {
            direction: WheelDirection::Up,
        },
    );
    assert_eq!(runtime.state().action_instance_id, first);
    runtime.handle(
        1100,
        InputEvent::Wheel {
            direction: WheelDirection::Up,
        },
    );
    assert_eq!(runtime.state().animation, "jump");
    assert_ne!(runtime.state().action_instance_id, first);
    runtime.handle(
        2100,
        InputEvent::Wheel {
            direction: WheelDirection::Down,
        },
    );
    assert_eq!(runtime.state().animation, "click");
    runtime.handle(3100, InputEvent::BuddyClick);
    assert_eq!(runtime.state().animation, "jump");
}

#[test]
fn a_diagonal_scroll_starts_a_matching_group_once_per_sample() {
    let mut runtime = runtime(json!([{
        "id":"scroll","trigger":{"type":"mouseInput","inputs":[
            {"type":"wheel","direction":"right"},
            {"type":"wheel","direction":"down"}
        ]},"effect":{"type":"playAnimation","animation":"click","retrigger":"restart"}
    }]));
    let diagonal = InputEvent::DiagonalWheel {
        left: false,
        up: false,
    };
    let initial = runtime.state().action_instance_id;
    runtime.handle(100, diagonal.clone());
    let first = runtime.state().action_instance_id;
    assert_eq!(runtime.state().animation, "click");
    assert_eq!(first, initial + 1);
    runtime.handle(100, diagonal);
    assert_eq!(runtime.state().action_instance_id, first + 1);
}

#[test]
fn a_diagonal_scroll_does_not_fall_through_after_starting_its_group() {
    for (retrigger, cooldown_ms) in [("ignore", 0), ("restart", 200)] {
        let mut runtime = runtime(json!([
            {"id":"scroll","trigger":{"type":"mouseInput","inputs":[
                {"type":"wheel","direction":"right"},
                {"type":"wheel","direction":"down"}
            ]},"effect":{"type":"playAnimation","animation":"click","priority":100,
                "interruption":"replace","retrigger":retrigger,"cooldownMs":cooldown_ms}},
            {"id":"vertical","trigger":{"type":"wheel","direction":"down"},
                "effect":{"type":"playAnimation","animation":"jump","priority":10}}
        ]));
        runtime.handle(
            100,
            InputEvent::DiagonalWheel {
                left: false,
                up: false,
            },
        );
        assert_eq!(
            runtime.state().animation,
            "click",
            "{retrigger}, {cooldown_ms} ms"
        );
        assert_eq!(runtime.performance(100).reactions_started, 1);

        runtime.handle(
            101,
            InputEvent::Wheel {
                direction: WheelDirection::Down,
            },
        );
        assert_eq!(runtime.state().animation, "jump");
    }
}

#[test]
fn a_rejected_group_input_cannot_change_the_button_that_ends_playback() {
    let mut data = data(json!([{
        "id":"press","trigger":{"type":"mouseInput","inputs":[
            {"type":"mouseDown","button":"primary"},
            {"type":"mouseDown","button":"secondary"}
        ]},"effect":{"type":"playAnimation","animation":"click","priority":10,
            "stopOnRelease":true,"durationMs":1000}
    }]));
    data.project.cursor_follow = Some(
        serde_json::from_value(json!({
            "enabled":true,"priority":100,"stopDistanceDip":0,
            "bands":[{"minDistanceDip":0,"speedDipPerSecond":100,"animation":"walk"}]
        }))
        .unwrap(),
    );
    let mut runtime = Runtime::new(
        validate_parts(data.project, data.character).unwrap(),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    runtime.handle(
        100,
        InputEvent::MouseDown {
            button: MouseButton::Primary,
        },
    );
    runtime.handle(110, InputEvent::CursorMove { x: 950.0, y: 150.0 });
    runtime.handle(
        120,
        InputEvent::MouseDown {
            button: MouseButton::Secondary,
        },
    );
    assert_eq!(runtime.performance(120).ignored_priority, 1);

    runtime.handle(
        130,
        InputEvent::MouseUp {
            button: MouseButton::Primary,
        },
    );
    assert_eq!(runtime.state().source, AnimationSource::CursorFollow);
    assert_eq!(runtime.performance(130).reactions_cancelled, 1);
}

#[test]
fn diagonal_scroll_keeps_axis_order_for_distinct_bindings() {
    let mut runtime = runtime(json!([
        {"id":"horizontal","trigger":{"type":"wheel","direction":"right"},
            "effect":{"type":"playAnimation","animation":"click","interruption":"finish","priority":10}},
        {"id":"vertical","trigger":{"type":"wheel","direction":"down"},
            "effect":{"type":"playAnimation","animation":"jump","priority":100}}
    ]));
    runtime.handle(
        100,
        InputEvent::DiagonalWheel {
            left: false,
            up: false,
        },
    );
    assert_eq!(runtime.state().animation, "click");

    runtime.handle(
        2000,
        InputEvent::DiagonalWheel {
            left: true,
            up: false,
        },
    );
    assert_eq!(runtime.state().animation, "jump");
}

#[test]
fn buddy_click_is_distinct_from_global_mouse_events_and_drag() {
    let mut runtime = runtime(json!([
        {"id":"global","trigger":{"type":"mouseDown","button":"primary"},"effect":{"type":"playAnimation","animation":"jump"}},
        {"id":"buddy-click","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"celebrate"}},
        {"id":"drag","trigger":{"type":"drag"},"effect":{"type":"sustainAnimation","animation":"walk"}}
    ]));
    runtime.handle(
        10,
        InputEvent::MouseDown {
            button: MouseButton::Primary,
        },
    );
    assert_eq!(runtime.state().animation, "jump");
    runtime.handle(20, InputEvent::DragStart);
    runtime.handle(30, InputEvent::BuddyClick);
    assert_eq!(runtime.state().animation, "walk");
    assert_eq!(runtime.performance(30).reactions_started, 1);

    runtime.handle(40, InputEvent::DragEnd);
    let mut controls = runtime.controls();
    controls.mouse = false;
    runtime.set_controls(50, controls);
    runtime.handle(60, InputEvent::BuddyClick);
    assert_eq!(runtime.state().animation, "celebrate");

    controls.active = false;
    runtime.set_controls(70, controls);
    runtime.handle(80, InputEvent::BuddyClick);
    assert_eq!(runtime.state().animation, "idle");
}

#[test]
fn click_cycles_only_when_playback_starts_and_keeps_its_place_after_hiding() {
    let mut buddy = runtime(json!([
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{
            "type":"playAnimation","animation":"click","cooldownMs":300,
            "variation":{"mode":"cycle","alternatives":["jump","celebrate"]}
        }},
        shot("higher", "KeyA", "celebrate", 100),
    ]));
    buddy.handle(0, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "click");
    buddy.handle(200, InputEvent::BuddyClick);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
    down(&mut buddy, 300, "KeyA");
    buddy.handle(301, InputEvent::BuddyClick);
    assert_eq!(buddy.displayed_binding_id(), Some("higher"));
    buddy.handle(900, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "jump");
    buddy.tick(1100);
    assert_eq!(buddy.state().animation, "jump");
    buddy.handle(1300, InputEvent::OverlayVisibility { visible: false });
    buddy.handle(1400, InputEvent::OverlayVisibility { visible: true });
    buddy.handle(1400, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "celebrate");
    buddy.handle(2100, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "click");
}

#[test]
fn idle_shuffles_in_complete_rounds_and_preview_resumes_the_same_order() {
    let bindings = json!([
        {"id":"fidget","trigger":{"type":"idleFor","seconds":1},"effect":{
            "type":"playAnimation","animation":"celebrate","durationMs":100,
            "variation":{"mode":"shuffle","alternatives":["click","jump"]}
        }},
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{
            "type":"playAnimation","animation":"click","durationMs":100
        }},
    ]);
    let mut buddy = runtime(bindings.clone());
    assert!(buddy.prime_motion_variation("fidget", 42, 0));
    buddy.handle(1000, InputEvent::BuddyClick);
    buddy.tick(1000);
    assert_eq!(buddy.displayed_binding_id(), Some("tap"));
    buddy.tick(1100);
    let mut order = Vec::new();
    for index in 0..9 {
        let now = 2100 + u64::from(index) * 1100;
        buddy.tick(now);
        assert_eq!(buddy.displayed_binding_id(), Some("fidget"));
        let animation = buddy.state().animation;
        let mut preview = runtime(bindings.clone());
        assert!(preview.prime_motion_variation("fidget", 42, index));
        preview.tick(1000);
        assert_eq!(preview.state().animation, animation);
        order.push(animation);
        buddy.tick(now + 100);
        assert_eq!(buddy.state().source, AnimationSource::Idle);
    }
    for round in order.as_chunks::<3>().0 {
        let mut clips: Vec<_> = round.iter().map(String::as_str).collect();
        clips.sort_unstable();
        assert_eq!(clips, ["celebrate", "click", "jump"]);
    }
    assert!(order.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn resource_duration_override_release_and_drag_take_effect_without_waiting_for_clip_end() {
    let mut binding = shot("press", "KeyA", "jump", 80);
    binding["effect"]["durationMs"] = 3000.into();
    binding["effect"]["stopOnRelease"] = true.into();
    let mut runtime = runtime(json!([binding,
        {"id":"held","trigger":{"type":"whileKeyDown","code":"KeyB"},"effect":{"type":"sustainAnimation","animation":"typing"}},
        {"id":"drag","trigger":{"type":"drag"},"effect":{"type":"sustainAnimation","animation":"walk"}}
    ]));
    down(&mut runtime, 0, "KeyA");
    runtime.advance(1000);
    assert_eq!(runtime.state().animation, "jump");
    up(&mut runtime, 1001, "KeyA");
    assert_eq!(runtime.state().animation, "idle");
    down(&mut runtime, 1100, "KeyB");
    assert_eq!(runtime.state().animation, "typing");
    runtime.handle(1200, InputEvent::DragStart);
    assert_eq!(runtime.state().animation, "walk");
    runtime.handle(1300, InputEvent::DragEnd);
    assert_eq!(runtime.state().animation, "typing");
    up(&mut runtime, 1301, "KeyB");
    assert_eq!(runtime.state().animation, "idle");
}
#[test]
fn gif_prepared_durations_control_one_shot_completion() {
    let mut data = data(json!([shot("gif", "KeyA", "jump", 50)]));
    let clip = data.render_plan.animations.get_mut("jump").unwrap();
    clip.frames.truncate(2);
    clip.frames[0].duration_ms = 80.0;
    clip.frames[1].duration_ms = 240.0;
    let mut runtime = Runtime::new(
        data,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point::default(),
        Point { x: 100.0, y: 100.0 },
    );
    down(&mut runtime, 0, "KeyA");
    runtime.advance(319);
    assert_eq!(runtime.state().animation, "jump");
    runtime.advance(320);
    assert_eq!(runtime.state().animation, "idle");
}

#[test]
fn user_timing_override_recalculates_speed_and_idle_deadline_and_rejects_invalid_values() {
    let mut runtime = runtime(
        json!([{ "id":"rate", "trigger":{"type":"typingRate","minKps":1.0}, "effect":{"type":"sustainAnimation","animation":"typing"} }]),
    );
    let timing = Timing {
        rate_window_ms: 1000,
        rate_evaluation_ms: 50,
        rate_stability_ms: 0,
        idle_timeout_ms: 150,
    };
    runtime.set_timing(0, timing);
    tap(&mut runtime, 0, "KeyA");
    assert_eq!(runtime.state().animation, "typing");
    runtime.advance(149);
    assert_eq!(runtime.state().animation, "typing");
    runtime.advance(150);
    assert_eq!(runtime.state().animation, "idle");
    runtime.set_timing(
        200,
        Timing {
            idle_timeout_ms: 0,
            ..timing
        },
    );
    assert_eq!(runtime.project().project.defaults.timing, timing);
}

#[test]
fn timer_completion_retries_after_a_higher_priority_typing_animation_ends() {
    let mut project = data(json!([
        {"id":"typing","trigger":{"type":"typingRate","minKps":0.5},"effect":{"type":"sustainAnimation","animation":"typing","priority":100}},
        {"id":"completion","trigger":{"type":"timerCompleted","phase":"countdown"},
          "effect":{"type":"playAnimation","animation":"jump","durationMs":100,"priority":50}}
    ]));
    project.project.timer = Some(TimerDefaults {
        enabled: true,
        ..TimerDefaults::default()
    });
    project.project.defaults.timing.rate_stability_ms = 0;
    project.project.defaults.timing.idle_timeout_ms = 700;
    let mut buddy = Runtime::new(
        project,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        },
        Point { x: 100.0, y: 100.0 },
        Point { x: 100.0, y: 100.0 },
    );
    down(&mut buddy, 0, "KeyA");
    buddy.handle(
        200,
        InputEvent::TimerCompleted {
            phase: TimerCompletion::Countdown,
        },
    );
    buddy.tick(200);
    assert_eq!(buddy.state().animation, "typing");
    assert!(buddy.timer_reaction_pending());
    buddy.tick(700);
    assert_eq!(buddy.state().animation, "jump");
    assert!(!buddy.timer_reaction_pending());
    buddy.tick(800);
    assert_eq!(buddy.state().animation, "idle");
}

#[test]
fn timer_completion_waits_for_click_and_drag_and_uses_motion_variations() {
    let mut project = data(json!([
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click","durationMs":200}},
        {"id":"timer","trigger":{"type":"timerCompleted","phase":"countdown","alternatives":["focus"]},"effect":{
            "type":"playAnimation","animation":"jump","durationMs":100,"cooldownMs":300,
            "variation":{"mode":"cycle","alternatives":["celebrate"]}
        }},
    ]));
    project.project.timer = Some(TimerDefaults {
        enabled: true,
        ..Default::default()
    });
    let mut buddy = Runtime::new(
        project,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 800.0,
        },
        Point::default(),
        Point { x: 100.0, y: 100.0 },
    );
    let completion = InputEvent::TimerCompleted {
        phase: TimerCompletion::Countdown,
    };
    let focus = InputEvent::TimerCompleted {
        phase: TimerCompletion::Focus,
    };
    buddy.handle(
        50,
        InputEvent::TimerCompleted {
            phase: TimerCompletion::Break,
        },
    );
    buddy.tick(50);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    buddy.handle(100, completion.clone());
    buddy.handle(100, InputEvent::BuddyClick);
    buddy.tick(100);
    assert_eq!(buddy.state().animation, "click");
    buddy.tick(300);
    assert_eq!(buddy.state().animation, "jump");
    buddy.handle(450, focus.clone());
    buddy.tick(450);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    buddy.handle(500, InputEvent::DragStart);
    buddy.handle(600, focus);
    buddy.tick(650);
    assert_eq!(buddy.state().source, AnimationSource::Drag);
    buddy.handle(700, InputEvent::DragEnd);
    buddy.tick(700);
    assert_eq!(buddy.state().animation, "celebrate");

    buddy.handle(900, InputEvent::DragStart);
    buddy.handle(1000, completion.clone());
    buddy.handle(4100, InputEvent::DragEnd);
    buddy.tick(4100);
    assert_eq!(buddy.state().source, AnimationSource::Idle);

    buddy.handle(4200, completion);
    buddy.set_overlay_visible(4200, false);
    buddy.set_overlay_visible(4250, true);
    buddy.tick(4250);
    assert_eq!(buddy.state().source, AnimationSource::Idle);
}

#[test]
fn timer_start_keeps_playing_when_input_capture_resumes_after_the_popup() {
    let mut project = data(json!([
        {"id":"start","trigger":{"type":"timerStarted","phase":"countdown"},"effect":{
            "type":"playAnimation","animation":"jump","durationMs":300
        }},
        shot("key", "KeyA", "click", 50),
    ]));
    project.project.timer = Some(TimerDefaults {
        enabled: true,
        ..Default::default()
    });
    project.project.bindings[0].sound = Some(SoundCue {
        resource: "cue".into(),
        volume: 1.0,
    });
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 800.0,
    };
    let mut buddy = Runtime::new(
        project,
        bounds,
        Point::default(),
        Point { x: 100.0, y: 100.0 },
    );
    let enabled = Controls {
        keyboard: true,
        mouse: true,
        ..buddy.controls()
    };
    let popup_open = Controls {
        keyboard: false,
        mouse: false,
        ..enabled
    };
    let countdown = Some(TimerPhase::Countdown);
    let start = InputEvent::TimerStarted {
        phase: TimerPhase::Countdown,
    };

    buddy.set_controls(0, enabled);
    buddy.set_controls(10, popup_open);
    buddy.set_timer_phase(20, countdown);
    buddy.handle(20, start.clone());
    buddy.tick(20);
    let playing = buddy.state();
    assert_eq!(playing.animation, "jump");
    assert_eq!(playing.sound.as_ref().unwrap().resource, "cue");

    buddy.set_controls(30, enabled);
    buddy.handle(30, InputEvent::Reset);
    buddy.handle(
        30,
        InputEvent::Rearm {
            keys: vec!["KeyA".into()],
            buttons: vec![],
        },
    );
    let resumed = buddy.state();
    assert_eq!(resumed.animation, "jump");
    assert_eq!(resumed.epoch, playing.epoch);
    assert_eq!(resumed.action_instance_id, playing.action_instance_id);
    assert_eq!(resumed.animation_elapsed_ms, 10.0);
    assert_eq!(resumed.sound.as_ref().unwrap().resource, "cue");
    buddy.tick(319);
    assert_eq!(buddy.state().animation, "jump");
    buddy.tick(320);
    assert_eq!(buddy.state().animation, "idle");
    down(&mut buddy, 321, "KeyA");
    assert_eq!(buddy.state().animation, "idle");
    up(&mut buddy, 322, "KeyA");

    buddy.set_timer_phase(330, None);
    buddy.set_timer_phase(340, countdown);
    buddy.handle(340, start);
    buddy.tick(340);
    assert_eq!(buddy.state().animation, "jump");
    buddy.set_controls(
        350,
        Controls {
            active: false,
            ..enabled
        },
    );
    assert_eq!(buddy.state().animation, "idle");

    buddy.set_controls(360, enabled);
    down(&mut buddy, 370, "KeyA");
    assert_eq!(buddy.state().animation, "click");
    buddy.set_controls(380, popup_open);
    assert_eq!(buddy.state().animation, "idle");
}

#[test]
fn timer_group_uses_directional_idle_after_start_hold_and_drag() {
    let mut project = data(json!([
        {"id":"start","trigger":{"type":"timerStarted","phase":"countdown","alternatives":["focus"]},"effect":{"type":"playAnimation","animation":"jump","durationMs":100}},
        {"id":"hold","trigger":{"type":"buddyLongPress","holdMs":600},"effect":{"type":"playAnimation","animation":"celebrate","durationMs":100}},
        {"id":"tap","trigger":{"type":"buddyClick"},"effect":{"type":"playAnimation","animation":"click","durationMs":100}},
        {"id":"drag","trigger":{"type":"drag"},"effect":{"type":"sustainAnimation","animation":"walk"}},
        {"id":"finish","trigger":{"type":"timerCompleted","phase":"break"},"effect":{"type":"playAnimation","animation":"celebrate","durationMs":100}}
    ]));
    project.project.timer = Some(TimerDefaults {
        enabled: true,
        ..Default::default()
    });
    project.project.idle_groups = serde_json::from_value(json!([{
        "id":"work","states":["countdown","focus"],"animation":"walk","cursorMode":"custom",
        "directions":{"upLeft":{"animation":"typing","mirror":true}}
    }]))
    .unwrap();
    let mut buddy = Runtime::new(
        project,
        Rect {
            x: 0.,
            y: 0.,
            width: 1000.,
            height: 800.,
        },
        Point { x: 100., y: 100. },
        Point { x: 100., y: 100. },
    );
    buddy.set_timer_phase(10, Some(TimerPhase::Countdown));
    buddy.handle(
        10,
        InputEvent::TimerStarted {
            phase: TimerPhase::Countdown,
        },
    );
    buddy.tick(10);
    assert_eq!(buddy.state().animation, "jump");
    buddy.handle(20, InputEvent::CursorMove { x: 0., y: 0. });
    buddy.tick(110);
    assert_eq!(buddy.state().animation, "typing");
    assert!(buddy.state().facing_left);
    buddy.handle(120, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "click");
    buddy.tick(220);
    buddy.handle(221, InputEvent::BuddyLongPress);
    assert_eq!(buddy.state().animation, "celebrate");
    buddy.tick(321);
    buddy.handle(330, InputEvent::DragStart);
    assert_eq!(buddy.state().source, AnimationSource::Drag);
    buddy.handle(350, InputEvent::DragEnd);
    assert_eq!(buddy.state().animation, "typing");
    let idle_instance = buddy.state().action_instance_id;
    buddy.set_timer_phase(400, Some(TimerPhase::Focus));
    assert_eq!(buddy.state().action_instance_id, idle_instance);
    buddy.handle(410, InputEvent::BuddyClick);
    assert_eq!(buddy.state().animation, "click");
    buddy.handle(420, InputEvent::DragStart);
    assert_eq!(buddy.state().source, AnimationSource::Drag);
    buddy.handle(530, InputEvent::DragEnd);
    assert_eq!(buddy.state().animation, "typing");
    buddy.set_timer_phase(550, None);
    assert_eq!(buddy.state().animation, "idle");
    for (at, phase) in [
        (600, TimerCompletion::ShortBreak),
        (800, TimerCompletion::LongBreak),
    ] {
        buddy.handle(at, InputEvent::TimerCompleted { phase });
        buddy.tick(at);
        assert_eq!(buddy.displayed_binding_id(), Some("finish"));
    }
}

#[test]
fn weighted_motions_follow_relative_weights_and_preview_replays_the_same_draws() {
    let bindings = json!([{
        "id":"weighted", "trigger":{"type":"buddyClick"}, "effect":{
            "type":"playAnimation", "animation":"click", "durationMs":1,
            "variation":{"mode":"weighted", "alternatives":["jump","celebrate"], "weights":[3,1,0]}
        }
    }]);
    let mut buddy = runtime(bindings.clone());
    assert!(buddy.prime_motion_variation("weighted", 42, 0));
    let mut main = 0;
    for index in 0..4096 {
        buddy.handle(u64::from(index) * 10, InputEvent::BuddyClick);
        let animation = buddy.state().animation;
        match animation.as_str() {
            "click" => main += 1,
            "jump" => {}
            unexpected => panic!("weight zero selected {unexpected}"),
        }
        if index == 137 {
            let mut preview = runtime(bindings.clone());
            assert!(preview.prime_motion_variation("weighted", 42, index));
            preview.handle(0, InputEvent::BuddyClick);
            assert_eq!(preview.state().animation, animation);
        }
    }
    assert!(
        (2949..=3195).contains(&main),
        "expected about 75%, drew {main} of 4096"
    );
}
