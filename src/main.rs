use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{HtmlAudioElement, KeyboardEvent};
use yew::prelude::*;

// Bigger board: was 10 x 6 (60 cells), now 12 x 10 (120 cells)
const GRID_WIDTH: i32 = 12;
const GRID_HEIGHT: i32 = 10;

// Default (normal / medium) moves
const DEFAULT_MOVES: u32 = 24;

#[derive(Clone, Copy, PartialEq)]
struct Position {
    x: i32,
    y: i32,
}

// Fireflies spread across the larger board
fn initial_fireflies() -> Vec<Position> {
    vec![
        Position { x: 1, y: 1 },
        Position { x: 4, y: 2 },
        Position { x: 7, y: 3 },
        Position { x: 2, y: 4 },
        Position { x: 9, y: 1 },
        Position { x: 10, y: 2 },
        Position { x: 3, y: 7 },
        Position { x: 8, y: 6 },
        Position { x: 6, y: 8 },
        Position { x: 11, y: 4 },
    ]
}

// Helper: play an <audio> element by its DOM id
fn play_sound(id: &str) {
    if let Some(window) = web_sys::window() {
        if let Some(document) = window.document() {
            if let Some(elem) = document.get_element_by_id(id) {
                if let Ok(audio) = elem.dyn_into::<HtmlAudioElement>() {
                    // Best effort; ignore any play() errors (autoplay policies, etc.)
                    let _ = audio.play();
                }
            }
        }
    }
}

#[function_component(App)]
fn app() -> Html {
    // Game state
    let started = use_state(|| false);
    let finished = use_state(|| false);
    let moves_left = use_state(|| DEFAULT_MOVES);
    let selected_moves = use_state(|| DEFAULT_MOVES); // configurable duration

    let colin = use_state(|| Position { x: 2, y: 2 });
    let luan = use_state(|| Position { x: 2, y: 3 });
    let fireflies = use_state(initial_fireflies);
    let caught = use_state(|| 0_u32);

    // Static obstacles (wrapped in Rc so they can be shared)
    let trees: Rc<Vec<Position>> = Rc::new(vec![
        Position { x: 0, y: 5 },
        Position { x: 1, y: 5 },
        Position { x: 2, y: 5 },
        Position { x: 3, y: 5 },
        Position { x: 4, y: 5 },
        Position { x: 8, y: 2 },
        Position { x: 9, y: 2 },
        Position { x: 10, y: 2 },
    ]);

    let rocks: Rc<Vec<Position>> = Rc::new(vec![
        Position { x: 5, y: 7 },
        Position { x: 6, y: 7 },
        Position { x: 7, y: 7 },
        Position { x: 9, y: 8 },
        Position { x: 10, y: 8 },
    ]);

    // Difficulty selection (affects selected_moves)
    let set_easy = {
        let selected_moves = selected_moves.clone();
        Callback::from(move |_| selected_moves.set(40)) // Easy
    };
    let set_medium = {
        let selected_moves = selected_moves.clone();
        Callback::from(move |_| selected_moves.set(DEFAULT_MOVES)) // 24
    };
    let set_hard = {
        let selected_moves = selected_moves.clone();
        Callback::from(move |_| selected_moves.set(16)) // Hard
    };

    // Start / restart button
    let on_start = {
        let started = started.clone();
        let finished = finished.clone();
        let moves_left = moves_left.clone();
        let selected_moves = selected_moves.clone();
        let caught = caught.clone();
        let fireflies = fireflies.clone();
        let colin = colin.clone();
        let luan = luan.clone();

        Callback::from(move |_| {
            started.set(true);
            finished.set(false);
            let total = *selected_moves;
            moves_left.set(total);
            caught.set(0);
            fireflies.set(initial_fireflies());
            colin.set(Position { x: 2, y: 2 });
            luan.set(Position { x: 2, y: 3 });

            // Start ambience immediately on button click (user gesture)
            play_sound("forest-ambience");
        })
    };

    // Keyboard handler for arrow keys
    let onkeydown = {
        let started = started.clone();
        let finished = finished.clone();
        let moves_left = moves_left.clone();
        let colin = colin.clone();
        let luan = luan.clone();
        let fireflies = fireflies.clone();
        let caught = caught.clone();

        // share obstacles with this closure
        let trees_for_key = Rc::clone(&trees);
        let rocks_for_key = Rc::clone(&rocks);

        Callback::from(move |e: KeyboardEvent| {
            // Only allow movement when game is started and not finished
            if !*started || *finished || *moves_left == 0 {
                return;
            }

            // Prevent page from scrolling with arrow keys
            e.prevent_default();

            let key = e.key();
            let mut new_pos = *colin;

            match key.as_str() {
                "ArrowUp" => {
                    if new_pos.y > 0 {
                        new_pos.y -= 1;
                    }
                }
                "ArrowDown" => {
                    if new_pos.y < GRID_HEIGHT - 1 {
                        new_pos.y += 1;
                    }
                }
                "ArrowLeft" => {
                    if new_pos.x > 0 {
                        new_pos.x -= 1;
                    }
                }
                "ArrowRight" => {
                    if new_pos.x < GRID_WIDTH - 1 {
                        new_pos.x += 1;
                    }
                }
                _ => {}
            }

            // If Colin didn't move, do nothing
            if new_pos == *colin {
                return;
            }

            // Block movement into obstacles
            let blocked = trees_for_key.iter().any(|p| *p == new_pos)
                || rocks_for_key.iter().any(|p| *p == new_pos);

            if blocked {
                // Bump into a tree / rock; no position change, no move consumed
                return;
            }

            let old_colin = *colin;

            // Luan follows Colin's previous position
            luan.set(old_colin);
            colin.set(new_pos);

            // Check for collected fireflies
            let mut list = (*fireflies).clone();
            let before = list.len();

            list.retain(|p| !(p.x == new_pos.x && p.y == new_pos.y));

            let collected_now = before - list.len();
            if collected_now > 0 {
                caught.set(*caught + collected_now as u32);

                // Play the short "seconds" sound whenever a firefly is caught
                play_sound("forest-seconds");
            }

            fireflies.set(list);

            // Each move consumes one "hour"
            let remaining = *moves_left;
            if remaining > 0 {
                let next = remaining - 1;
                moves_left.set(next);

                if next == 0 {
                    finished.set(true);
                }
            }
        })
    };

    // Build the grid (Colin, Luan, obstacles, fireflies)
    let grid: Vec<Html> = {
        let mut rows_html: Vec<Html> = Vec::new();

        for y in 0..GRID_HEIGHT {
            let mut cells: Vec<Html> = Vec::new();

            for x in 0..GRID_WIDTH {
                let pos = Position { x, y };
                let mut symbol = "·".to_string();

                if pos == *colin {
                    symbol = "🧒".to_string(); // Colin
                } else if pos == *luan {
                    symbol = "🧑".to_string(); // Luan
                } else if (*fireflies).iter().any(|p| *p == pos) {
                    symbol = "✨".to_string(); // Firefly
                } else if trees.iter().any(|p| *p == pos) {
                    symbol = "🌳".to_string(); // Tree
                } else if rocks.iter().any(|p| *p == pos) {
                    symbol = "🪨".to_string(); // Rock
                }

                cells.push(html! {
                    <div class="cell">{ symbol }</div>
                });
            }

            rows_html.push(html! {
                <div class="row">
                    { for cells }
                </div>
            });
        }

        rows_html
    };

    html! {
        <div class="game-root" tabindex="0" {onkeydown}>
            <h1>{ "24 Hours in the Forest" }</h1>
            <p>
                { "Use the arrow keys to move Colin. Luan follows right behind! " }
                { "Avoid trees 🌳 and rocks 🪨, and try to collect as many glowing fireflies ✨ as you can before bedtime." }
            </p>

            {
                if !*started {
                    // Intro story panel + difficulty selector
                    html! {
                        <div class="intro">
                            <h2>{ "Story Intro" }</h2>
                            <p>
                                { "You and Dad are camping deep in the forest. " }
                                { "The stars are bright, the crickets are singing, " }
                                { "and magical fireflies are blinking all around you. " }
                                { "Choose Easy, Medium, or Hard to decide how long your night lasts, then see how many fireflies you and Luan can catch together!" }
                            </p>

                            <p><strong>{ "Choose your night length:" }</strong></p>
                            <div>
                                <button onclick={set_easy.clone()}>{ "Easy (40 moves)" }</button>
                                <button onclick={set_medium.clone()}>{ "Medium (24 moves)" }</button>
                                <button onclick={set_hard.clone()}>{ "Hard (16 moves)" }</button>
                            </div>
                            <p>
                                { format!("Current setting: {} moves", *selected_moves) }
                            </p>

                            <button onclick={on_start.clone()}>{ "Start Camping!" }</button>
                        </div>
                    }
                } else {
                    // Main game UI
                    html! {
                        <>
                            <div class="hud">
                                <span>{ format!("Moves left: {}", *moves_left) }</span>
                                <span>{ format!("Fireflies caught: {}", *caught) }</span>
                                {
                                    if *finished {
                                        html! {
                                            <span class="finished">
                                                { "Great job! Camping time is over. Press Restart to play again." }
                                            </span>
                                        }
                                    } else {
                                        html! {}
                                    }
                                }
                            </div>

                            <div class="play-area">
                                { for grid }
                            </div>

                            <div class="controls">
                                <p>
                                    { "Tip: Click in the green area above once, then use the arrow keys to move." }
                                </p>
                                <button onclick={on_start}>{ "Restart" }</button>
                            </div>

                            <div class="sounds">
                                <p>{ "Optional sounds (click to test them too):" }</p>
                                <audio
                                    id="forest-ambience"
                                    src="sounds/forest_24_hours.mp3"
                                    controls=true autoplay=true
                                >
                                </audio>
                                <audio
                                    id="forest-seconds"
                                    src="sounds/forest_24_seconds.mp3"
                                    controls=true
                                >
                                </audio>
                            </div>
                        </>
                    }
                }
            }
        </div>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}