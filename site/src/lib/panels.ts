// All answers are readable without a script. Only show the selector
// when each of its buttons has a corresponding panel.
export function selectPanel(selector: string, initial: number) {
  const group = document.querySelector<HTMLElement>(".filters")!
  const buttons = group.querySelectorAll("button")
  const panels = document.querySelectorAll<HTMLElement>(selector)
  if (buttons.length !== panels.length || !panels[initial]) return
  function select(index: number) {
    buttons.forEach((button, i) =>
      button.setAttribute("aria-pressed", String(index === i))
    )
    panels.forEach((panel, i) => (panel.hidden = i !== index))
  }
  buttons.forEach((button, i) =>
    button.addEventListener("click", () => select(i))
  )
  select(initial)
  group.hidden = false
}
