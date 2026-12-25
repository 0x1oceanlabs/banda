use super::*;

#[tokio::test]
async fn a_form_question_takes_what_the_person_fills_in() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "choose a colour").await;
    let thread = sent["task"].clone();
    let view = world.until(&thread, asking).await;
    let question = view.items.last().unwrap();
    let Body::Question {
        title,
        choices,
        form: Some(form),
        ..
    } = &question.body
    else {
        panic!("a Question with a form: {question:?}")
    };
    assert_eq!(title, "Which colour?");
    let answers: Vec<_> = choices.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(answers, ["Submit", "Skip"]);
    let fields: Vec<_> = form.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(fields, ["Colour", "Other"]);

    let answer = |choice: &str, values: Value| {
        let params = json!({ "item": question.id, "choice": choice, "values": values });
        world.call(world.person(), "agents.answer", params)
    };
    let green = answer("accept", json!({ "question_0": "Green" })).await;
    assert_eq!(
        green.unwrap_err().code,
        Code::Invalid,
        "not one of its colours"
    );
    answer("accept", json!({ "question_0": "Blue" }))
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(last_reply(&view), "message: You chose Blue.");

    let again = world.send(Some(&thread), "choose once more").await;
    let view = world.until(&thread, asking).await;
    let skip = json!({ "item": view.items.last().unwrap().id, "choice": "decline" });
    world
        .call(world.person(), "agents.answer", skip)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(last_reply(&view), "message: You skipped the question.");
}

/// Its Agent closed it, and said no why (#4001).
#[tokio::test]
async fn a_question_the_harness_stops_waiting_for_closes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "choose quickly").await;
    let agent = agent_of(&view);
    assert!(
        matches!(
            view.items[1].body,
            Body::Question {
                state: QuestionState::Closed,
                closed_by: Some(by),
                closed_why: None,
                ..
            } if by == agent
        ),
        "{:?}",
        view.items[1]
    );
    assert_eq!(last_reply(&view), "message: The question was cancelled.");
}

/// A message says no to the Question its Person saw, in one step: refused,
/// it leaves the Question open (#4071).
#[tokio::test]
async fn a_persons_message_says_no_to_the_question_they_saw() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let view = world.until(&sent["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    let said = |more: Value| {
        let mut params = json!({ "task": sent["task"], "text": "no, this", "asked": question });
        (params.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        params
    };

    // It answers no message there is, so it does not go, nor does its no.
    let nowhere = said(json!({ "replies": ItemId::new() }));
    let refused = world.call(world.person(), "agents.send", nowhere).await;
    assert!(refused.is_err());
    let view = world.thread(&sent["task"]).await;
    assert_eq!(asked_of(&view, question), Some(QuestionState::Open));
    // An Agent's word is no Person's.
    let by_agent = world
        .call(agent_of(&view), "agents.send", said(json!({})))
        .await;
    assert_eq!(by_agent.unwrap_err().code, Code::Invalid);

    (world
        .call(world.person(), "agents.send", said(json!({})))
        .await)
        .unwrap();
    // Just this once: never the answer its Harness would keep.
    assert_eq!(
        world.events_of(&sent["task"], "question.answered").await,
        [json!({ "item": question, "choice": "reject" })]
    );
    let view = world
        .until(&sent["task"], |v| {
            texts(v).contains(&"message: You said: no, this".to_owned())
        })
        .await;
    let texts = texts(&view);
    assert!(texts.contains(&"message: I did not run the check.".to_owned()));

    // Seen a moment before it was answered: the message goes all the same.
    (world
        .call(world.person(), "agents.send", said(json!({})))
        .await)
        .unwrap();
    assert_eq!(
        (world.events_of(&sent["task"], "question.answered").await).len(),
        1
    );

    // Into the turn that asks: its Harness has the no, then the message.
    let steered = world.send(None, "please ask first").await;
    let view = world.until(&steered["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    let params =
        json!({ "task": steered["task"], "text": "no, that", "asked": question, "steer": true });
    (world.call(world.person(), "agents.send", params).await).unwrap();
    let view = world
        .until(&steered["task"], |v| {
            state(v, &steered["turn"]).is_some_and(|s| !s.ongoing())
        })
        .await;
    assert_eq!(asked_of(&view, question), Some(QuestionState::Answered));
    let said = self::texts(&view);
    assert!(
        said.contains(&"message: I did not run the check.".to_owned()),
        "{said:?}"
    );
}

/// Only the Agent's own Question takes a message as a no: a sub-agent's, an
/// App's and another Task's stay open as it goes (ADR 0103, decision 28).
#[tokio::test]
async fn a_message_leaves_open_what_the_agent_did_not_ask_itself() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let says = |thread: &Value, question: ItemId| {
        let params = json!({ "task": thread, "text": "go on", "asked": question });
        world.call(world.person(), "agents.send", params)
    };

    let lanes = world.send(None, "sub-agents asks").await;
    let view = world.until(&lanes["task"], asking).await;
    let (lanes_own, _) = open(&view).unwrap();
    says(&lanes["task"], lanes_own).await.unwrap();
    let view = world.thread(&lanes["task"]).await;
    assert_eq!(asked_of(&view, lanes_own), Some(QuestionState::Open));

    let (thread, _) = world.finish(None, "hello").await;
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let ask = ItemId::new();
    let choices = json!([{ "id": "deny", "name": "Deny", "allows": false, "always": false }]);
    let asked = json!({ "thread": thread, "ask": ask, "title": "Use it?", "choices": choices });
    world.call(agent, "browser.asked", asked).await.unwrap();
    world.until(&thread, |v| asked_of(v, ask).is_some()).await;
    says(&thread, ask).await.unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(asked_of(&view, ask), Some(QuestionState::Open));

    let other = world.send(None, "please ask first").await;
    let view = world.until(&other["task"], asking).await;
    let (others, _) = open(&view).unwrap();
    says(&thread, others).await.unwrap();
    let view = world.thread(&other["task"]).await;
    assert_eq!(asked_of(&view, others), Some(QuestionState::Open));
}
