//! Prints the TypeScript types of the API. `pnpm types` writes them into the interface.

use jdesk_core::api::*;
use jdesk_core::record::*;
use ts_rs::{Config, TS};

fn main() {
    // Every number the API sends fits a JavaScript number, so no `bigint`.
    let config = Config::default().with_large_int("number");

    println!("// Generated from the Rust types by `pnpm types`. Do not edit.\n");
    println!("export const API_VERSION = {API_VERSION};\n");

    println!("/** Each method's parameters and the `result` of its reply. */");
    println!("export interface Methods {{");
    print_method::<HelloParams>(&config);
    print_method::<ChatsListParams>(&config);
    print_method::<ChatHistoryParams>(&config);
    print_method::<ChangesSinceParams>(&config);
    println!("}}\n");

    print_type::<HelloParams>(&config);
    print_type::<HelloReply>(&config);
    print_type::<ChatsListParams>(&config);
    print_type::<ChatPlace>(&config);
    print_type::<ChatsListReply>(&config);
    print_type::<ChatHistoryParams>(&config);
    print_type::<ChatHistoryReply>(&config);
    print_type::<ChangesSinceParams>(&config);
    print_type::<ChangesSinceReply>(&config);

    print_type::<Protocol>(&config);
    print_type::<RequestID>(&config);
    print_type::<RequestMessage>(&config);
    print_type::<ReplyMessage>(&config);
    print_type::<ErrorMessage>(&config);
    print_type::<ErrorBody>(&config);
    print_type::<ErrorData>(&config);
    print_type::<ErrorCode>(&config);
    print_type::<HelperMessage>(&config);
    print_type::<HelperEvent>(&config);
    print_type::<Changed>(&config);
    print_type::<Stream>(&config);
    print_type::<Gone>(&config);

    print_type::<Row>(&config);
    print_type::<Chat>(&config);
    print_type::<ChatStatus>(&config);
    print_type::<HoldReason>(&config);
    print_type::<Origin>(&config);
    print_type::<Segment>(&config);
    print_type::<Agent>(&config);
    print_type::<SegmentSource>(&config);
    print_type::<Turn>(&config);
    print_type::<TurnKind>(&config);
    print_type::<TurnStatus>(&config);
    print_type::<CancelStep>(&config);
    print_type::<Message>(&config);
    print_type::<Role>(&config);
    print_type::<ToolCall>(&config);
    print_type::<FileDiff>(&config);
    print_type::<Subagent>(&config);
    print_type::<AgentRequest>(&config);
    print_type::<Usage>(&config);
    print_type::<QueuedPrompt>(&config);
    print_type::<serde_json::Value>(&config);
}

fn print_method<Params>(config: &Config)
where
    Params: Method + TS,
    Params::Reply: TS,
{
    let params = Params::name(config);
    let reply = Params::Reply::name(config);
    println!(
        "  \"{}\": {{ params: {params}; result: {reply} }};",
        Params::NAME
    );
}

/// A type that is used and not printed here fails the interface's type check, because nothing defines it.
fn print_type<Type: TS>(config: &Config) {
    if let Some(docs) = Type::docs() {
        print!("{docs}");
    }
    println!("export {}\n", Type::decl(config));
}
