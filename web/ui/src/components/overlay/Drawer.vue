<script setup lang="ts">
import {
    DrawerClose,
    DrawerContent,
    DrawerDescription,
    DrawerHandle,
    DrawerOverlay,
    DrawerPortal,
    DrawerRoot,
    DrawerTitle,
    DrawerTrigger,
} from 'reka-ui'
import { computed, shallowRef, useAttrs, watch } from 'vue'
import { words } from '../../words'
import TwButton from '../button/Button.vue'
import { glyphs } from '../icon/glyphs'
import type { OverlayParts } from './parts'
import { useOpenedOnce } from './useOpenedOnce'

// The root renders nothing: attributes (`class`, reka's content events) are the sheet's.
defineOptions({ inheritAttrs: false })

/** A sheet swiped back to its edge. For a dialog that is a sheet only on a phone use `Modal`. */
const props = withDefaults(defineProps<
    OverlayParts & {
        /** The title for assistive tech only: the slot brings its own heading and padding. */
        bare?: boolean
        side?: 'bottom' | 'left' | 'right'
        /** `trap-focus` keeps the scrim but leaves background isolation to the host. */
        modal?: boolean | 'trap-focus'
        /** Bottom only. Heights in pixels, or fractions of the viewport up to 1. */
        snapPoints?: number[]
    }
>(), { side: 'bottom', modal: true })
const snapPoint = defineModel<number | null>('snapPoint')
const bottom = computed(() => props.side === 'bottom')
// Zero competes with dismissal and can leave a modal scrim with no visible sheet.
const snaps = computed(() => {
    const heights = bottom.value ? props.snapPoints?.filter(height => height > 0) : undefined
    return heights?.length ? heights : undefined
})
function onSnap(value: string | number | null) {
    if (snaps.value && typeof value !== 'string') snapPoint.value = value
}
function onOutside(event: Event) {
    if (!props.modal) event.preventDefault()
}

const open = defineModel<boolean>('open', { default: false })
const opened = useOpenedOnce(open)
const close = computed(() => (props.persistent || props.bare ? undefined : (props.closeLabel ?? words().close)))
const attrs = useAttrs()
// No description: none is referenced, so reka does not warn of a missing one.
const content = () => (props.description ? attrs : { 'aria-describedby': undefined, ...attrs })
// Reka gives the focus back to its own trigger only: an opener outside it gets it back too.
const opener = shallowRef<HTMLElement>()
watch(
    open,
    (on) => {
        if (!on || !props.modal || typeof document === 'undefined') return
        const active = document.activeElement
        opener.value = active instanceof HTMLElement && active !== document.body ? active : undefined
    },
    { immediate: true },
)

function onOpenChange(value: boolean, details?: { cancel(): void }) {
    if (!value && props.persistent) return details?.cancel()
    open.value = value
}
</script>

<template>
    <DrawerRoot :open="open" :modal :swipe-direction="side === 'bottom' ? 'down' : side"
        :snap-points="snaps" :snap-point="snaps ? snapPoint : undefined"
        @update:snap-point="onSnap" @update:open="onOpenChange">
        <DrawerTrigger v-if="$slots.trigger" as-child>
            <slot name="trigger" />
        </DrawerTrigger>
        <DrawerPortal v-if="opened">
            <DrawerOverlay v-if="modal"
                class="fixed inset-0 layer-overlay bg-scrim data-[state=open]:animate-fade-in data-[state=closed]:animate-fade-out" />
            <DrawerContent
                :initial-focus="!!modal"
                :final-focus="modal && (opener ?? true)"
                @interact-outside="onOutside"
                :data-snap="snaps ? '' : undefined"
                :class="[
                    modal === 'trap-focus' && 'pointer-events-auto',
                    bottom ? ['inset-x-0 bottom-0 rounded-t-xl border-x-0 border-b-0 safe-pb', snaps ? 'h-dvh' : 'max-h-[92dvh]'] : 'inset-y-0 w-80 max-w-[calc(100vw-3rem)] safe-py',
                ]"
                v-bind="content()"
                class="tw-drawer tw-pop fixed layer-overlay flex flex-col safe-px">
                <DrawerHandle v-if="bottom" class="mx-auto mt-2.5 h-1 w-9 shrink-0 cursor-grab rounded-full bg-stroke-2" />
                <!-- biome-ignore lint/a11y/noStaticElementInteractions: Reka loops Tab from child controls even without a focus trap. -->
                <div :class="snaps ? 'tw-scroll flex-1' : 'contents'" @keydown.tab="!modal && $event.stopPropagation()">
                    <header :class="bare ? 'sr-only' : 'flex items-start gap-u-3 px-u-6 pt-u-4'">
                        <div class="min-w-0 flex-1">
                            <DrawerTitle class="type-dialog text-fg-1">{{ title }}</DrawerTitle>
                            <DrawerDescription v-if="description" class="type-hint mt-u-1 text-fg-3">
                                {{ description }}
                            </DrawerDescription>
                        </div>
                        <span v-if="count !== undefined" class="type-meta shrink-0 self-center tabular-nums text-fg-3">{{ count }}</span>
                        <DrawerClose v-if="close" as-child>
                            <TwButton variant="ghost" size="sm" square :icon="glyphs.x" :aria-label="close" />
                        </DrawerClose>
                    </header>
                    <div class="tw-scroll flex-1" :class="!bare && [snaps && 'min-h-11', flush ? 'pt-u-4 pb-u-6' : 'p-u-6']">
                        <slot />
                    </div>
                    <footer v-if="$slots.actions" class="flex justify-end gap-u-2 p-u-6 pt-0 *:flex-1">
                        <slot name="actions" />
                    </footer>
                </div>
            </DrawerContent>
        </DrawerPortal>
    </DrawerRoot>
</template>
