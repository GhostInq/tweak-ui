<script setup lang="ts">
import { computed, ref, type StyleValue, useTemplateRef } from 'vue'
import type { Size } from '../../options'
import { words } from '../../words'
import { glyphs } from '../icon/glyphs'
import TwIcon from '../icon/Icon.vue'
import { HEIGHTS, omit, useField } from './field'

// `class` and `style` dress the frame; every other attribute is the native input's.
defineOptions({ inheritAttrs: false })
const FRAME = ['class', 'style']

const props = withDefaults(
    defineProps<{
        type?: string
        placeholder?: string
        disabled?: boolean
        /** A password's eye: it shows and masks the text, no tab stop. Named by the words' `reveal`, or by this text. */
        reveal?: boolean | string
        /** A clear button while there is text: it empties the field and keeps the focus there. Named as `reveal`. */
        clear?: boolean | string
        autocomplete?: string
        size?: Size
    }>(),
    { type: 'text', autocomplete: 'off', size: 'md' },
)

const [model, modifiers] = defineModel<string | number>({
    default: '',
    set(value) {
        if (typeof value !== 'string') return value
        if (modifiers.trim) value = value.trim()
        if (modifiers.number) {
            const n = Number.parseFloat(value)
            return Number.isNaN(n) ? value : n
        }
        return value
    },
})

const emit = defineEmits<{ /** Enter outside an IME composition. */ submit: [] }>()
// The Enter that picks an IME candidate is the composition's; Safari reports that one as key 229.
function onEnter(event: KeyboardEvent) {
    if (!event.isComposing && event.keyCode !== 229) emit('submit')
}

const field = useField()
const input = useTemplateRef('input')
const revealed = ref(false)
const inputType = computed(() => (props.type === 'password' && revealed.value ? 'text' : props.type))
// A part's own text, else the app's word; with neither it is left out.
const revealName = computed(() => (props.reveal === true ? words().reveal : props.reveal || undefined))
const clearName = computed(() => (props.clear === true ? words().clear : props.clear || undefined))

// A bare readonly attribute arrives as the empty string.
function readOnly(attrs: Record<string, unknown>) {
    const value = attrs.readonly ?? attrs.readOnly
    return value === '' || Boolean(value)
}

// Chromium resets the selection when the type changes; the next frame puts it back.
function toggleReveal() {
    const el = input.value
    if (!el) return
    const { selectionStart, selectionEnd } = el
    revealed.value = !revealed.value
    requestAnimationFrame(() => el.setSelectionRange(selectionStart, selectionEnd))
}

function onClear() {
    model.value = ''
    input.value?.focus()
}

defineExpose({ focus: () => input.value?.focus(), blur: () => input.value?.blur() })
</script>

<template>
    <!-- biome-ignore lint/a11y/noLabelWithoutControl: the label wraps the native input below -->
    <label
        class="tw-field flex w-full cursor-text items-center gap-2 px-3 text-fg-1"
        :class="[HEIGHTS[size], disabled && 'pointer-events-none opacity-50', $attrs.class]"
        :style="$attrs.style as StyleValue">
        <span v-if="$slots.leading" class="flex shrink-0 items-center text-fg-3">
            <slot name="leading" />
        </span>
        <input
            ref="input"
            :id="field?.id"
            :aria-invalid="field?.invalid.value || undefined"
            :aria-describedby="field?.describedBy.value"
            v-model="model"
            v-bind="omit($attrs, FRAME)"
            :type="inputType"
            :placeholder
            :disabled
            :autocomplete
            :class="clearName && '[&::-webkit-search-cancel-button]:hidden'"
            class="type-field w-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-fg-3"
            @keydown.enter="onEnter" />
        <span v-if="$slots.trailing" class="flex shrink-0 items-center text-fg-3">
            <slot name="trailing" />
        </span>
        <button
            v-if="clearName && model !== '' && !readOnly($attrs)"
            type="button"
            class="touch-target flex shrink-0 items-center text-fg-3 transition-colors hover:text-fg-1"
            :disabled
            :aria-label="clearName"
            @mousedown.prevent
            @click="onClear">
            <TwIcon :name="glyphs.x" />
        </button>
        <button
            v-if="type === 'password' && revealName"
            type="button"
            tabindex="-1"
            class="flex shrink-0 items-center text-fg-3 transition-colors hover:text-fg-1"
            :disabled
            :aria-label="revealName"
            :aria-pressed="revealed"
            @mousedown.prevent
            @click="toggleReveal">
            <TwIcon :name="revealed ? glyphs.eyeOff : glyphs.eye" />
        </button>
    </label>
</template>
