//! Draws one mail with a design, in the sandbox `niwoe_mail::web` gives it.
//! Not for people: it reads the mail from its input.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    niwoe_mail::web::run_helper(&args);
}
