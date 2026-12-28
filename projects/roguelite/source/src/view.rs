use crate::model::{Filters, Game, Library, Preferences, Profile, Recommendation};
use crate::recommender::trait_label;
use maud::{DOCTYPE, Markup, html};

pub fn home(
    library: &Library,
    preferences: &Preferences,
    filters: &Filters,
    recommendations: &[Recommendation],
    visible: &[Recommendation],
    profile: &Profile,
    contrast: Option<&Recommendation>,
) -> Markup {
    let return_to = current_url(filters);
    let reference_name = library
        .games
        .iter()
        .find(|game| game.id == filters.reference)
        .map(|game| game.name.as_str())
        .unwrap_or("selected game");
    let avoid_name = library
        .games
        .iter()
        .find(|game| game.id == filters.avoid)
        .map(|game| game.name.as_str())
        .unwrap_or("selected game");
    let content = html! {
        @if !filters.reference.is_empty() || !filters.avoid.is_empty() {
            div class="session-context" role="status" {
                span {
                    strong { "Session intent" }
                    @if !filters.reference.is_empty() { " · more like " (reference_name) }
                    @if !filters.avoid.is_empty() { " · less like " (avoid_name) }
                    ". Saved preferences are unchanged."
                }
                a class="text-link" href=(current_url(&Filters { reference: String::new(), avoid: String::new(), ..filters.clone() })) { "Clear session intent" }
            }
        }
        section class="spotlight" aria-label="Your top recommendation" {
            @if let Some(top) = recommendations.first() {
                (hero(top, preferences, &return_to))
            } @else {
                div class="hero empty-hero" {
                    p class="eyebrow" { "NO MATCHES" }
                    h2 { "Nothing in this mood—yet." }
                    p { "Try a broader playtime cap or choose For you." }
                    a class="button primary" href="/" { "Reset filters" }
                }
            }
            (profile_panel(profile))
        }

        @if recommendations.len() > 1 {
            section class="contenders" aria-labelledby="contenders-title" {
                div class="section-heading compact" {
                    div { p class="eyebrow" { "ALSO WORTH A RUN" } h2 id="contenders-title" { "Strong contenders" } }
                    p { "Close mechanical matches, weighted by tier and left-to-right position." }
                }
                div class="contender-grid" {
                    @for (index, recommendation) in recommendations.iter().skip(1).take(3).enumerate() {
                        (contender(recommendation, index + 2))
                    }
                }
            }
        }

        @if let Some(opposite) = contrast {
            (contrast_card(opposite))
        }

        section class="library" id="library" aria-labelledby="library-title" {
            div class="section-heading" {
                div {
                    p class="eyebrow" { "YOUR LOW-HOURS BACKLOG" }
                    h2 id="library-title" { "Find your next run" }
                }
                span class="count" { (visible.len()) " games" }
            }
            (filter_form(filters))
            div class="results-note" {
                span { "Strictly under " (format_hours(filters.cap)) " played. Unplayed games count as zero." }
                @if !preferences.dismissed.is_empty() {
                    form method="post" action="/restore" {
                        input type="hidden" name="return_to" value=(return_to);
                        button class="text-button" type="submit" { "Restore " (preferences.dismissed.len()) " dismissed" }
                    }
                }
                @if !preferences.completed.is_empty() {
                    form method="post" action="/restore-completed" {
                        input type="hidden" name="return_to" value=(return_to);
                        button class="text-button" type="submit" { "Restore " (preferences.completed.len()) " completed" }
                    }
                }
            }
            @if visible.is_empty() {
                div class="empty" {
                    h3 { "No games match this view" }
                    p { "Clear the search, change the play filter, or restore dismissed or completed games." }
                    a class="button" href="/" { "Clear all filters" }
                }
            } @else {
                div class="game-grid" {
                    @for recommendation in visible {
                        (game_card(recommendation, preferences, &return_to))
                    }
                }
            }
        }
    };
    layout(
        "Roguelite Next Run",
        content,
        &library.label,
        preferences.shortlist.len(),
    )
}

fn hero(recommendation: &Recommendation, preferences: &Preferences, return_to: &str) -> Markup {
    let game = &recommendation.game;
    let shortlisted = preferences.shortlist.contains(&game.id);
    let completed = preferences.completed.contains(&game.id);
    html! {
        article class="hero" {
            div class="hero-glow" aria-hidden="true" {}
            div class="hero-art" {
                span class="fallback" { (game.name) }
                img src=(cover(game)) alt=(format!("{} cover", game.name));
                span class="match-badge" { strong { (recommendation.score) "%" } small { "MATCH" } }
            }
            div class="hero-copy" {
                p class="eyebrow" { "YOUR #1 NEXT RUN" }
                h2 { (game.name) }
                div class="trait-list" { (traits(recommendation)) }
                p class="reason" { (recommendation.reason) }
                @if let Some(tradeoff) = &recommendation.tradeoff { p class="tradeoff" { "Trade-off: " (tradeoff) } }
                @if let Some(evidence) = &recommendation.evidence { div class="evidence-note" { strong { "Evidence: " (evidence.level) } span { (evidence.summary) } } }
                p class="game-why" { (game.why) }
                div class="game-stats" { (stats(game)) }
                div class="hero-actions" {
                    a class="button primary" href=(game.launch_url()) { "Play on Steam" }
                    (shortlist_button(game, shortlisted, return_to, true))
                    (completed_button(game, completed, return_to, true))
                    a class="button ghost" href=(detail_url(game)) { "Why this?" }
                }
                p class="microcopy" { "Owned in your library · no purchase suggestions" }
            }
        }
    }
}

fn profile_panel(profile: &Profile) -> Markup {
    html! {
        aside class="profile-panel" aria-labelledby="profile-title" {
            p class="eyebrow" { "BUILT FROM YOUR TIER LIST" }
            h2 id="profile-title" { "Your ranked taste profile" }
            p class="muted" { "Your S and A tiers lead every recommendation. Lower tiers contribute less; F-tier games count against similar picks." }
            div class="leanings" {
                @for (name, value) in &profile.leanings {
                    div class="leaning" {
                        span { (name) }
                        div class="meter" aria-hidden="true" { span style=(format!("width:{value}%")) {} }
                    }
                }
            }
            h3 { "Strongest signals" }
            ol class="anchor-list" {
                @for entry in &profile.anchors {
                    li {
                        span class="anchor-rank" { (&entry.tier) }
                        div { strong { (entry.game.name) } small { (entry.game.playtime()) " · ranked " (&entry.tier) } }
                    }
                }
            }
            a class="text-link" href="#how-it-works" { "How recommendations work ↓" }
        }
    }
}

fn contender(recommendation: &Recommendation, rank: usize) -> Markup {
    let game = &recommendation.game;
    html! {
        a class="contender" href=(detail_url(game)) {
            div class="contender-art" {
                span class="fallback" { (game.name) }
                img src=(cover(game)) alt="" loading="lazy";
            }
            div class="contender-copy" {
                span class="rank-label" { "#" (rank) " · " (recommendation.score) "% match" }
                h3 { (game.name) }
                p { (recommendation.reason) }
                small { (game.playtime()) " · " (steam_rating(game)) }
            }
            span class="arrow" aria-hidden="true" { "↗" }
        }
    }
}

fn contrast_card(recommendation: &Recommendation) -> Markup {
    let game = &recommendation.game;
    html! {
        section class="contrast-section" aria-labelledby="contrast-title" {
            div class="section-heading compact" {
                div { p class="eyebrow" { "CONNECTED DISCOVERY" } h2 id="contrast-title" { "A connected change of pace" } }
                p { "High quality, unranked, connected by a real mechanic, but different in a meaningful dimension." }
            }
            a class="contender contrast" href=(detail_url(game)) {
                div class="contender-art" {
                    span class="fallback" { (game.name) }
                    img src=(cover(game)) alt="" loading="lazy";
                }
                div class="contender-copy" {
                    span class="rank-label" { (recommendation.score) "% CONTRAST" }
                    h3 { (game.name) }
                    p { (recommendation.reason) }
                    small { (game.playtime()) " · " (steam_rating(game)) }
                }
                span class="arrow" aria-hidden="true" { "↗" }
            }
        }
    }
}

fn filter_form(filters: &Filters) -> Markup {
    html! {
        form class="filters" method="get" action="/" id="filters" {
            div class="search-field" {
                label for="q" { "Search" }
                input id="q" name="q" type="search" value=(filters.q) placeholder="Title or gameplay…" autocomplete="off";
            }
            (select_field("mood", "Mood", &filters.mood, &[
                ("all", "For you"), ("action", "Action"), ("deckbuilder", "Deckbuilders"),
                ("tactical", "Tactical"), ("quick", "Quick runs"), ("coop", "Co-op"),
            ]))
            (select_field("play", "Progress", &filters.play, &[
                ("all", "All progress"), ("unplayed", "Unplayed"), ("started", "Started"),
                ("queue", "Shortlisted"),
            ]))
            (select_field("cap", "Played less than", &filters.cap.to_string(), &[
                ("2", "2 hours"), ("5", "5 hours"), ("10", "10 hours"),
            ]))
            (select_field("curiosity", "Curiosity", &filters.curiosity, &[
                ("familiar", "Familiar · direct"), ("balanced", "Balanced · fit + variety"),
                ("surprising", "Surprising · bounded detours"),
            ]))
            (select_field("sort", "Sort", &filters.sort, &[
                ("match", "Best match"), ("rating", "Highest rated"),
                ("least", "Least played"), ("name", "Name A–Z"),
            ]))
            input type="hidden" name="reference" value=(filters.reference);
            input type="hidden" name="avoid" value=(filters.avoid);
            button class="button primary apply" type="submit" { "Apply" }
            a class="button ghost reset" href="/" title="Reset filters" { "Reset" }
        }
        nav class="mood-shortcuts" aria-label="Quick mood filters" {
            span { "I want:" }
            @for (value, label) in [("all", "Anything"), ("action", "Action"), ("deckbuilder", "Cards & builds"), ("tactical", "A thinker"), ("quick", "A quick hit"), ("coop", "Co-op")] {
                a class=(if filters.mood == value { "active" } else { "" }) href=(mood_url(filters, value)) { (label) }
            }
        }
    }
}

fn select_field(name: &str, label: &str, current: &str, options: &[(&str, &str)]) -> Markup {
    html! {
        div class="select-field" {
            label for=(name) { (label) }
            select id=(name) name=(name) {
                @for (value, text) in options {
                    @if current == *value {
                        option value=(value) selected { (text) }
                    } @else {
                        option value=(value) { (text) }
                    }
                }
            }
        }
    }
}

fn game_card(
    recommendation: &Recommendation,
    preferences: &Preferences,
    return_to: &str,
) -> Markup {
    let game = &recommendation.game;
    let shortlisted = preferences.shortlist.contains(&game.id);
    let completed = preferences.completed.contains(&game.id);
    html! {
        article class="game-card" {
            a class="card-art" href=(detail_url(game)) aria-label=(format!("About {}", game.name)) {
                span class="fallback" { (game.name) }
                img src=(cover(game)) alt="" loading="lazy";
                span class="card-match" { (recommendation.score) "%" }
            }
            div class="card-body" {
                div class="card-heading" {
                    a href=(detail_url(game)) { h3 { (game.name) } }
                    span class="score" title="Wilson score from the Steam export" { (game.score.map_or("—".to_owned(), |score| score.to_string())) }
                }
                div class="trait-list small" { (traits(recommendation)) }
                p class="card-reason" { (recommendation.reason) }
                div class="card-footer" {
                    small { (game.playtime()) }
                    (shortlist_button(game, shortlisted, return_to, false))
                    (completed_button(game, completed, return_to, false))
                }
            }
        }
    }
}

fn shortlist_button(game: &Game, shortlisted: bool, return_to: &str, large: bool) -> Markup {
    html! {
        form method="post" action=(format!("/shortlist/{}", game.id)) class=(if large { "large-shortlist" } else { "" }) {
            input type="hidden" name="return_to" value=(return_to);
            button class=(if shortlisted { "button shortlist selected" } else { "button shortlist" }) type="submit" aria-pressed=(shortlisted) title=(if shortlisted { "Remove from shortlist" } else { "Add to shortlist" }) {
                span aria-hidden="true" { (if shortlisted { "✓" } else { "+" }) }
                (if large { if shortlisted { "Shortlisted" } else { "Shortlist" } } else { "" })
            }
        }
    }
}

fn completed_button(game: &Game, completed: bool, return_to: &str, large: bool) -> Markup {
    let label = if completed {
        "Completed"
    } else {
        "Mark completed"
    };
    html! {
        form method="post" action=(format!("/complete/{}", game.id)) class=(if large { "large-shortlist" } else { "" }) {
            input type="hidden" name="return_to" value=(return_to);
            button class=(if completed { "button shortlist selected" } else { "button shortlist" }) type="submit" aria-pressed=(completed) aria-label=(label) title=(label) {
                span aria-hidden="true" { "✓" }
                (if large { label } else { "" })
            }
        }
    }
}

fn traits(recommendation: &Recommendation) -> Markup {
    html! {
        @for feature in recommendation.traits.iter().filter(|feature| {
            ["deckbuilder", "tactical", "bullet", "platformer", "shooter", "quick", "coop", "builds", "action", "strategy"].contains(feature)
        }).take(3) {
            span class="trait" { (trait_label(feature)) }
        }
    }
}

fn stats(game: &Game) -> Markup {
    html! {
        span { strong { (game.playtime()) } small { "YOUR PLAYTIME" } }
        span { strong { (game.positive.map_or("Not rated".to_owned(), |score| format!("{score}%"))) } small { "STEAM POSITIVE" } }
        span { strong { (game.reviews.map_or("—".to_owned(), compact_number)) } small { "REVIEWS" } }
    }
}

fn steam_rating(game: &Game) -> String {
    game.positive.map_or("No Steam rating".to_owned(), |score| {
        format!("{score}% Steam")
    })
}

fn compact_number(number: u64) -> String {
    if number >= 1_000_000 {
        format!("{:.1}m", number as f64 / 1_000_000.0)
    } else if number >= 1_000 {
        format!("{:.1}k", number as f64 / 1_000.0)
    } else {
        number.to_string()
    }
}

fn cover(game: &Game) -> String {
    format!("/cover/{}.jpg", game.id)
}

fn detail_url(game: &Game) -> String {
    format!("/game/{}", game.id)
}

fn current_url(filters: &Filters) -> String {
    serde_urlencoded::to_string(filters)
        .map_or_else(|_| "/".to_owned(), |query| format!("/?{query}"))
}

fn mood_url(filters: &Filters, mood: &str) -> String {
    let mut next = filters.clone();
    next.mood = mood.to_owned();
    current_url(&next)
}

fn format_hours(hours: f64) -> String {
    format!("{hours:.0} h")
}

pub fn detail(
    recommendation: &Recommendation,
    preferences: &Preferences,
    library: &Library,
) -> Markup {
    let game = &recommendation.game;
    let shortlisted = preferences.shortlist.contains(&game.id);
    let dismissed = preferences.dismissed.contains(&game.id);
    let completed = preferences.completed.contains(&game.id);
    let content = html! {
        a class="back-link" href="/" { "← Back to recommendations" }
        article class="detail-card" {
            div class="detail-art" {
                span class="fallback" { (game.name) }
                img src=(cover(game)) alt=(format!("{} cover", game.name));
            }
            div class="detail-copy" {
                p class="eyebrow" { (recommendation.score) "% PERSONAL MATCH" }
                h1 class="detail-title" { (game.name) }
                div class="trait-list" { (traits(recommendation)) }
                p class="reason" { (recommendation.reason) }
                @if let Some(tradeoff) = &recommendation.tradeoff { p class="tradeoff" { "Trade-off: " (tradeoff) } }
                @if let Some(evidence) = &recommendation.evidence { div class="evidence-note" { strong { "Evidence: " (evidence.level) } span { (evidence.summary) } } }
                div class="session-actions" {
                    a class="button ghost" href=(format!("/?q=&mood=all&play=all&sort=match&cap=10&curiosity=balanced&reference={}&avoid=", game.id)) { "More like this" }
                    a class="button ghost" href=(format!("/?q=&mood=all&play=all&sort=match&cap=10&curiosity=balanced&reference=&avoid={}", game.id)) { "Less like this · this session" }
                }
                div class="game-stats" { (stats(game)) }
                div class="detail-actions" {
                    a class="button primary" href=(game.launch_url()) { "Play on Steam" }
                    (shortlist_button(game, shortlisted, "/", true))
                    (completed_button(game, completed, "/", true))
                    a class="button ghost" href=(game.steam_url()) target="_blank" rel="noreferrer" { "Steam page ↗" }
                }
                form method="post" action=(format!("/dismiss/{}", game.id)) {
                    input type="hidden" name="return_to" value="/";
                    button class="text-button danger" type="submit" {
                        (if dismissed { "Restore this recommendation" } else { "Not for me — dismiss this game" })
                    }
                }
            }
            div class="detail-description" {
                h2 { "Why it fits this list" }
                p { (game.why) }
                dl {
                    div { dt { "Category" } dd { (game.group) } }
                    div { dt { "Release date" } dd { (game.release.as_deref().unwrap_or("Unknown")) } }
                    div { dt { "Steam app ID" } dd { (game.id) } }
                    @if !game.tags.is_empty() {
                        div { dt { "Steam tags" } dd { (game.tags.join(" · ")) } }
                    }
                }
                p class="microcopy" { "The match score is a local heuristic, not a prediction or a sponsored placement." }
            }
        }
    };
    layout(
        &game.name,
        content,
        &library.label,
        preferences.shortlist.len(),
    )
}

pub fn error_page(message: &str, library: Option<&Library>) -> Markup {
    let label = library.map_or("Roguelite library".to_owned(), |library| {
        library.label.clone()
    });
    layout(
        "Something went wrong",
        html! {
            section class="empty error-page" {
                p class="eyebrow" { "COULD NOT COMPLETE THAT" }
                h1 { "The run failed. Your library is still here." }
                p { (message) }
                a class="button primary" href="/" { "Return home" }
            }
        },
        &label,
        0,
    )
}

fn layout(title: &str, content: Markup, library_label: &str, shortlist_count: usize) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en-GB" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta name="theme-color" content="#0e0e17";
                meta name="description" content="Personalised roguelite recommendations for games in your library with under ten hours played.";
                title {
                    @if title == "Roguelite Next Run" {
                        (title)
                    } @else {
                        (title) " · Roguelite Next Run"
                    }
                }
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                link rel="stylesheet" href="/style.css";
                script src="/app.js" defer {}
            }
            body {
                div class="pixel-sky" aria-hidden="true" {
                    span class="moon" {}
                    span class="star one" {} span class="star two" {} span class="star three" {}
                    div class="mountains" {}
                }
                div class="page" {
                    header class="mast" {
                        a class="brand" href="/" aria-label="Roguelite Next Run home" {
                            img src="/favicon.svg" width="52" height="52" alt="";
                            span { strong { "Roguelite Next Run" } small { "A sister site to your tier list" } }
                        }
                        nav class="top-nav" aria-label="Main navigation" {
                            a href="/tier-list" { "Tier list" }
                            a href="/?play=queue&cap=10&mood=all&sort=match" { "Shortlist" span class="nav-count" { (shortlist_count) } }
                            a class="rust-badge" href="/api/health" title="Rust server health" { span {} " Rust online" }
                        }
                    }
                    main { (content) }
                    footer class="footer" {
                        section id="how-it-works" {
                            details {
                                summary { "How the recommender works" }
                                div class="help-grid" {
                                    p { strong { "1 · Read your tiers" } " Your main tier list supplies the taste signals. S-tier games carry the most weight, then A, B and C." }
                                    p { strong { "2 · Inspect the item network" } " Curated mechanics, bounded public-description vectors and direct/two-hop paths are compared locally. Reasons name real anchors, evidence and trade-offs." }
                                    p { strong { "3 · Keep it controllable" } " Only curated roguelites below the cap are eligible. Curiosity and session references change the current hand; Bayesian quality and weak robust playtime support it without replacing explicit tiers." }
                                }
                            }
                        }
                        div class="library-update" {
                            div { strong { (library_label) } small { "Refresh locally. The CSV never leaves this computer." } }
                            form method="post" action="/refresh" enctype="multipart/form-data" {
                                input type="file" name="csv" accept=".csv,text/csv" required aria-label="Choose an updated Steam library CSV";
                                button class="button ghost" type="submit" { "Refresh CSV" }
                            }
                        }
                        div class="footer-bottom" {
                            span { "Rust + Axum · Maud HTML · local-first" }
                            span { a href="/tier-list" { "Main tier list" } " · " a href="/api/recommendations" { "Recommendation JSON" } }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{library, recommender};

    #[test]
    fn selects_render_exactly_one_selected_option() {
        let library = library::from_bytes(&library::fixture_csv(), "test").unwrap();
        let preferences = Preferences::default();
        let filters = Filters::default();
        let snapshot = serde_json::from_str(include_str!("../data/demo-tiers.json")).unwrap();
        let recommendations =
            recommender::recommend(&library.games, &preferences, &filters, &snapshot);
        let visible = recommender::filter_library(recommendations.clone(), &preferences, &filters);
        let profile = recommender::profile(&library.games, &snapshot);
        let rendered = home(
            &library,
            &preferences,
            &filters,
            &recommendations,
            &visible,
            &profile,
            recommender::contrast(&library.games, &preferences, &filters, &snapshot).as_ref(),
        )
        .into_string();
        assert!(!rendered.contains("selected=\"false\""));
        assert_eq!(rendered.matches("selected>").count(), 5);
        assert!(rendered.contains("Roguelite Next Run"));
    }
}
