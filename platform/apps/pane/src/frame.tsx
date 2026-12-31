/** What stands apart in a Tree with no Card around it, and what it
 * says where there is nothing. */
import { CARD_GROUND } from "@banda/ui/components/card"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@banda/ui/components/empty"

/** Its ground: a Card's own. */
export const FRAME = `overflow-hidden ${CARD_GROUND}`

export function Nothing({
  title,
  about,
}: {
  title: string
  about?: string | null
}) {
  return (
    <Empty className={FRAME}>
      <EmptyHeader>
        <EmptyTitle>{title}</EmptyTitle>
        {about && <EmptyDescription>{about}</EmptyDescription>}
      </EmptyHeader>
    </Empty>
  )
}
