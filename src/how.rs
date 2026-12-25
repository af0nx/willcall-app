//! How practice works, what it costs and what the program does on this computer: everything someone may wonder about, on a page of its own, so the first page doesn't have to say it.
use crate::{office::App, pages::{shell, stranger}, place::{self, NAME}};
use axum::{extract::State, http::HeaderMap, response::Response};
use maud::html;

pub async fn page(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    shell("How it works", "", 0, html! { div.stack.wide {
        div { h1 { "How it works" } p { "Real prices, made-up money. Nothing you do here reaches Polymarket." } }
        div.side-by.far {
            section.stack { h2 { "Who sells to you" }
                p { "Buying takes what’s really for sale, at the real price." }
                p { "In line, you start behind everyone who’s already there. It’s your turn when the shares before yours have sold, or when the price goes through yours. When nobody can tell who sold to whom, half counts." }
                p { "While " (NAME) " is closed, nobody keeps your place." } }
            section.stack { h2 { "What it costs" }
                p { "Buying right away has Polymarket’s fee. It’s highest at 50¢, where 100 shares pay $1.74. Waiting in line has none, and " (NAME) " adds nothing." }
                p { "Right after you buy, a bet is worth a little less than it cost. That’s the fee, and buyers always offer less than sellers ask." } }
            section.stack { h2 { "Where it flatters you" }
                ul.steps.dots { li { "Your bets don’t move the price. Real ones do, and big ones more." } li { "Nobody reacts to you. With real money, others can step in front of your order." } li { "Who wins a game has a price that’s seconds old. Everything else can be half a minute old." } } }
            section.stack { h2 { "On your computer" }
                p { "It asks Polymarket for public prices, and sends nothing about you or your bets to anyone. Only this computer can open this page." }
                p { "Closing the window leaves it running, so your orders keep their place. “Quit " (NAME) "” at the bottom closes it. The / key goes to the search from any page." }
                p.sm.mut { "Your practice account is in " span.path { (place::folder().display()) } ". Delete that folder and the program, and nothing is left." } }
            section.stack { h2 { "Real money" }
                p { "It isn’t open yet. It opens once Polymarket US agrees and someone from outside has checked this app. Then:" }
                ul.steps.dots {
                    li { "Your key stays in this computer’s own password store. It’s never sent to us." }
                    li { "You set the most at risk, the most on one order, and when to stop for the day." }
                    li { "Every order needs your face, finger or screen lock. Agents can suggest a bet, and only you can place it." }
                } }
            section.stack { h2 { "If it stops being fun" } p { "Call or text " a.nb href="tel:18006973738" { "1-800-MY-RESET" } " (1-800-697-3738), day or night. It’s free and confidential." } }
        }
    } })
}
