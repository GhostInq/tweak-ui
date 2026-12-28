<script setup lang="ts" generic="Value extends number | undefined">
import { NumberFieldDecrement, NumberFieldIncrement, NumberFieldInput, NumberFieldRoot } from 'reka-ui'
import { computed, nextTick, ref, watch } from 'vue'
import type { Size } from '../../options'
import { words } from '../../words'
import { glyphs } from '../icon/glyphs'
import TwIcon from '../icon/Icon.vue'
import { omit, useField } from './field'

// Attributes are reka's root's (`name`, `required`, `formatOptions`), but `aria-label`: the input's.
defineOptions({ inheritAttrs: false })
const HANDLED = ['aria-label', 'format-options', 'formatOptions']

const EXACT = new Intl.NumberFormat('en', { maximumFractionDigits: 20 })
const decimals = (value = 0) => EXACT.formatToParts(value).find((part) => part.type === 'fraction')?.value.length ?? 0

/** A number between `-` and `+`, as the GPUI kit's `number_input`: Up and Down step it, it clamps to its range on a step
 *  and when it is left, and the buttons take no focus. `staged`: an edit not sent yet, on the accent's edge. `compact`:
 *  the field alone, for a value another control sets too (a slider's). Named by a `TwFormField` or `aria-label`; its
 *  buttons by the words' `decrease` and `increase`, or `decrementLabel` and `incrementLabel`, and left out without.
 *  `placeholder`: it may be blank (`undefined`), showing that, for a value typed fresh each time. */
const props = withDefaults(
    defineProps<{
        min?: number
        max?: number
        step?: number
        decrementLabel?: string
        incrementLabel?: string
        staged?: boolean
        compact?: boolean
        disabled?: boolean
        /** The language its digits and decimal mark follow (a BCP 47 tag); reka's `en` without it. */
        locale?: string
        /** A typed value moves to the nearest step; off, any value in the range stays as typed. */
        snap?: boolean
        size?: Size
        placeholder?: string
    }>(),
    { step: 1, snap: true, size: 'md' },
)

// Reka reads its own text back on commit, so a fine step needs its digits; more of them would show a float's tail.
const format = computed(() => ({
    maximumFractionDigits: props.snap ? Math.max(3, decimals(props.step), decimals(props.min)) : 20,
}))

const model = defineModel<Value>()
const field = useField()
const steppers = computed(() => {
    const decrement = props.decrementLabel ?? words().decrease
    const increment = props.incrementLabel ?? words().increase
    return !props.compact && decrement && increment ? { decrement, increment } : undefined
})

// Reka commits a blank field as no value. Without a placeholder the caller always holds a number.
const shown = ref<number | undefined>(model.value)
watch(model, (value) => {
    shown.value = value
})
async function commit(value: number | undefined) {
    shown.value = value
    if (value !== undefined || props.placeholder !== undefined) model.value = value as Value
    // An ignored edit (including a disallowed blank) leaves the model unchanged, so its watcher won't restore the field.
    await nextTick()
    shown.value = model.value
}
</script>

<template>
    <!-- A wheel over the page must scroll it, not change a field it passes. -->
    <NumberFieldRoot
        v-bind="omit($attrs, HANDLED)"
        :format-options="($attrs.formatOptions ?? $attrs['format-options'] ?? format) as Intl.NumberFormatOptions"
        :model-value="shown"
        @update:model-value="commit"
        :min
        :max
        :step
        :disabled
        :locale
        :step-snapping="snap"
        disable-wheel-change
        class="tw-field tw-number flex items-stretch overflow-hidden"
        :class="[compact ? 'w-20 pointer-coarse:w-24' : 'w-full', disabled && 'opacity-50']"
        :data-size="size"
        :data-staged="staged || undefined">
        <NumberFieldDecrement
            v-if="steppers"
            tabindex="-1"
            :aria-label="steppers.decrement"
            class="tw-number-step flex shrink-0 items-center justify-center text-fg-2">
            <TwIcon :name="glyphs.minus" />
        </NumberFieldDecrement>
        <NumberFieldInput
            :id="field?.id"
            :aria-label="$attrs['aria-label'] as string | undefined"
            :aria-invalid="field?.invalid.value || undefined"
            :aria-describedby="field?.describedBy.value"
            :placeholder
            class="type-field min-w-0 flex-1 bg-transparent text-center tabular-nums text-fg-1 outline-none placeholder:text-fg-3"
            :class="steppers && 'border-x border-stroke-1'" />
        <NumberFieldIncrement
            v-if="steppers"
            tabindex="-1"
            :aria-label="steppers.increment"
            class="tw-number-step flex shrink-0 items-center justify-center text-fg-2">
            <TwIcon :name="glyphs.plus" />
        </NumberFieldIncrement>
    </NumberFieldRoot>
</template>
