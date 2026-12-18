/** A Question's place in the Thread: answered here where its Thread gives
 * it a card (ADR 0199), else on the composer (ADR 0058, decision 6). */
import { useCardInChat } from "../asking/InChat"
import { Question } from "../asking/Questions"
import type { EntryProps } from "./types"

export function QuestionEntry({ item, agent }: EntryProps<"question">) {
  return (
    <Question
      question={item.body}
      item={item.id}
      card={useCardInChat(item.id)}
      askedAt={item.at}
      agent={agent}
    />
  )
}
