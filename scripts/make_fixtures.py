import json
POLICY = " ".join([
 "You are the support assistant for a hardware store.",
 "Answer in at most four sentences and cite the policy section you used.",
 "Returns are accepted within thirty days with a receipt; store credit otherwise.",
 "Never promise delivery dates; point customers to the order page instead.",
 "Escalate safety questions about power tools to a human by calling the escalate tool.",
] * 12)
TOOLS_A = [
 {"name": "lookup_order", "description": "Find an order by its number.", "input_schema": {"type": "object", "properties": {"order": {"type": "string"}}, "required": ["order"]}},
 {"name": "check_stock", "description": "Stock level of a product at a store.", "input_schema": {"type": "object", "properties": {"sku": {"type": "string"}, "store": {"type": "string"}}, "required": ["sku"]}},
 {"name": "escalate", "description": "Hand the conversation to a human.", "input_schema": {"type": "object", "properties": {"reason": {"type": "string"}}, "required": ["reason"]}},
]
def anthropic(system_text, msgs, tools=TOOLS_A, model="claude-sonnet-5-5", ttl=None):
    cache_control = {"type": "ephemeral", **({"ttl": ttl} if ttl else {})}
    return {"model": model, "max_tokens": 512, "tools": tools,
            "system": [{"type": "text", "text": system_text, "cache_control": cache_control}],
            "messages": msgs}
def openai(system_text, msgs, model="claude-haiku-5-5"):
    return {"model": model, "messages": [{"role": "system", "content": system_text}] + msgs}
def jsonl(path, bodies):
    with open(path, "w") as f:
        for b in bodies: f.write(json.dumps(b) + "\n")
u = lambda t: {"role": "user", "content": t}
a = lambda t: {"role": "assistant", "content": t}

# clean: one conversation growing turn by turn, breakpoint on a stable system prompt
c1 = [u("Can I return a drill without a receipt?")]
c2 = c1 + [a("Yes, for store credit (section 1)."), u("And with the receipt?")]
c3 = c2 + [a("Then you get a refund within thirty days."), u("Thanks!")]
jsonl("fixtures/clean/anthropic-conversation.jsonl", [anthropic(POLICY, m) for m in (c1, c2, c3)])
# clean: separate sessions on an automatically cached system prompt; the date sits in the user turn
jsonl("fixtures/clean/openai-sessions.jsonl", [
    openai(POLICY, [u(f"Today is 2026-11-30T{h}:00:00Z. Is the hammer in stock?")]) for h in ("09", "10", "11")])
# clean: a recorded tape with string bodies and a non-LLM call
tape = {"version": 1, "interactions": [
    {"request": {"method": "GET", "url": "https://api.anthropic.com/v1/models"}, "response": {"status": 200}},
] + [
    {"request": {"method": "POST", "url": "https://api.anthropic.com/v1/messages",
                 "headers": {"content-type": "application/json"}, "body": json.dumps(anthropic(POLICY, m))},
     "response": {"status": 200}} for m in (c1, c2)]}
open("fixtures/clean/tape.json", "w").write(json.dumps(tape, indent=1) + "\n")

# broken: timestamp at the top of an automatically cached system prompt
jsonl("fixtures/broken/volatile-early.jsonl", [
    openai(f"Current time: 2026-11-30T10:{m}:00Z\n" + POLICY, [u("Is the hammer in stock?")]) for m in ("00", "05")])
# broken: same tools, different order
jsonl("fixtures/broken/tool-order.jsonl", [
    anthropic(POLICY, c1, TOOLS_A), anthropic(POLICY, c2, [TOOLS_A[1], TOOLS_A[0], TOOLS_A[2]])])
# broken: system prompt edited between calls
jsonl("fixtures/broken/system-changed.jsonl", [
    anthropic(POLICY, c1), anthropic(POLICY.replace("at most four sentences", "at most three sentences", 1), c2)])
# broken: session id inside the block that carries the breakpoint
jsonl("fixtures/broken/breakpoint-after-volatile.jsonl", [
    anthropic(POLICY + f"\nSession: {sid}", c) for sid, c in (
        ("7f9c2ba4-e88f-4d2a-9b1c-1f2e3d4c5b6a", c1), ("0b8e1f3a-2c4d-4e6f-8a9b-0c1d2e3f4a5b", c2))])

# short: the system prompt changes, but the prefix is below the 512-token minimum Sonnet 5.5
# caches, so the change costs nothing
import os
os.makedirs("fixtures/short", exist_ok=True)
SHORT = "You are the support assistant for a hardware store. Answer in at most four sentences."
jsonl("fixtures/short/system-changed.jsonl", [
    anthropic(SHORT, c1, []), anthropic(SHORT.replace("four", "three"), c2, [])])

# one-hour: the system-changed pair with a 1-hour breakpoint, so the miss costs the 1-hour write
os.makedirs("fixtures/one-hour", exist_ok=True)
jsonl("fixtures/one-hour/system-changed.jsonl", [
    anthropic(POLICY, c1, ttl="1h"),
    anthropic(POLICY.replace("at most four sentences", "at most three sentences", 1), c2, ttl="1h")])

# OpenAI Responses API: `instructions` is the system prompt, `input` holds the turns
TOOLS_RESPONSES = [{"type": "function", "name": t["name"], "description": t["description"],
                    "parameters": t["input_schema"], "strict": False} for t in TOOLS_A]
def responses(instructions, items, model="gpt-5"):
    return {"model": model, "instructions": instructions, "tools": TOOLS_RESPONSES, "input": items,
            "store": False}
# clean: one conversation growing turn by turn under stable instructions
jsonl("fixtures/clean/openai-responses.jsonl", [responses(POLICY, m) for m in (c1, c2, c3)])
# broken: instructions edited between calls
os.makedirs("fixtures/responses", exist_ok=True)
jsonl("fixtures/responses/system-changed.jsonl", [
    responses(POLICY, c1), responses(POLICY.replace("at most four sentences", "at most three sentences", 1), c2)])

# accepted: a docs date that changes once a release sits at the top of the cached system prompt.
# Thrift warns about it; the `.thrift.toml` beside the fixture accepts it.
os.makedirs("fixtures/accepted", exist_ok=True)
DATED = "Policy as of 2026-11-01.\n" + POLICY
jsonl("fixtures/accepted/docs-date.jsonl", [anthropic(DATED, m) for m in (c1, c2)])

# grouped: two customers' conversations interleaved in one log, keyed by `metadata.user_id`.
# Each customer has their own system prompt; Bob's is edited between his two calls.
# `fixtures/split` holds the same conversations as one file per customer.
def customer(user, system_text, msgs):
    return dict(anthropic(system_text, msgs), metadata={"user_id": user})
ALICE = POLICY + "\nCustomer: Alice, trade account, store 12."
BOB = POLICY + "\nCustomer: Bob, retail account, store 4."
BOB_EDITED = BOB.replace("at most four sentences", "at most three sentences", 1)
alice = [customer("alice", ALICE, m) for m in (c1, c2, c3)]
bob = [customer("bob", BOB, c1), customer("bob", BOB_EDITED, c2)]
os.makedirs("fixtures/interleaved", exist_ok=True)
os.makedirs("fixtures/split", exist_ok=True)
jsonl("fixtures/interleaved/sessions.jsonl", [alice[0], bob[0], alice[1], bob[1], alice[2]])
jsonl("fixtures/split/alice.jsonl", alice)
jsonl("fixtures/split/bob.jsonl", bob)

# Bedrock and Vertex AI: the system-changed pair as each platform records it. The model id is
# in the URL, not the body, and the body carries `anthropic_version` instead.
def platform(body, version):
    body = {k: v for k, v in body.items() if k != "model"}
    return {"anthropic_version": version, **body}
def call(url, body):
    return {"request": {"method": "POST", "url": url, "body": body}, "response": {"status": 200}}
EDITED = POLICY.replace("at most four sentences", "at most three sentences", 1)
os.makedirs("fixtures/bedrock", exist_ok=True)
BEDROCK = "https://bedrock-runtime.us-west-2.amazonaws.com/model/global.anthropic.claude-sonnet-5-5/invoke"
jsonl("fixtures/bedrock/system-changed.jsonl", [
    call(BEDROCK, platform(anthropic(POLICY, c1), "bedrock-2023-05-31")),
    call(BEDROCK, platform(anthropic(EDITED, c2), "bedrock-2023-05-31"))])
# Vertex AI on Haiku 4.5, whose id takes `@` before the snapshot date and whose minimum
# cacheable prefix is 4,096 tokens, so the system prompt is four policies long.
os.makedirs("fixtures/vertex", exist_ok=True)
VERTEX = ("https://aiplatform.googleapis.com/v1/projects/my-project/locations/global"
          "/publishers/anthropic/models/claude-haiku-4-5@20251001:rawPredict")
LONG = "\n".join([POLICY] * 4)
jsonl("fixtures/vertex/system-changed.jsonl", [
    call(VERTEX, platform(anthropic(LONG, c1), "vertex-2023-10-16")),
    call(VERTEX, platform(anthropic(LONG.replace("at most four sentences", "at most three sentences", 1), c2),
                          "vertex-2023-10-16"))])
