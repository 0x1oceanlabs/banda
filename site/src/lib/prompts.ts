// The dialog, the guide and /ask.md share both prompts.
function checks(docs: string) {
  return `Check https://banda.so and https://github.com/0x1oceanlabs/banda/releases/latest. Read the README and ${docs} at the stable release tag. Name the version, cite sources and flag what you can’t verify.

Write like a friend in my language. Use only public sources and my answers. Don’t inspect devices, request secrets, install anything or change settings.`
}

export const prompts = [
  {
    label: "Just me",
    text: `Banda told me to ask you why I shouldn’t install it. Bold move for a download page.

Give me the strongest reason to skip it in one sentence. Then look for three “Wait, I can do that?” moments in my day.

A chore I could quit doing. A little tool I could make tonight that fits my weird way of working. Something worth calling a friend over to my screen for.

Two sentences each. Show me what I do, what the agent does and what I end up with. What does Banda add to the tools I already use? Only keep scenes you can back up.

What runs where? What might my AI provider see? What do I keep if I switch agents? Give me your verdict. Try it, wait or skip it? If it fits, suggest one experiment with made-up files and a way to tell if it worked.

Give me a first take now. If you’re missing context, flag assumptions and ask about my work, computers, agents and privacy needs.

${checks("relevant docs")}`,
  },
  {
    label: "My team",
    text: `Banda says “Please try this at work.” You’re the colleague I’d trust to talk me out of putting it on our server.

Open with the best reason to say no in one sentence. Then find three moments that would make someone yell “Hey, come look at this!” across the room.

A chore we could retire. A handoff that usually starts with “Hang on, who has the file?” A slightly ridiculous tool we’d secretly use every Friday.

Two sentences each. Who does what, where does the agent run, and what can the next person actually pick up? Show where Banda earns its place over our usual tools. Skip any scene you can’t back up.

Who can connect, whose AI account is used and what could leave the server? Separate dealbreakers from unknowns. Try it, wait or skip it? If it fits, sketch a small pilot with fake data, a success check and a way to undo it.

Give us a first take now. If you’re missing context, flag assumptions and ask about our work, team size, operating systems, provider sign-ins and data rules.

${checks("docs/team-server.md")}`,
  },
]

export const promptFile =
  [
    "# Ask your agent",
    "Copy one prompt into the agent you use.",
    ...prompts.map(({ label, text }) => "## " + label + "\n\n" + text),
  ].join("\n\n") + "\n"
