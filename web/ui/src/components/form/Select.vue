<script setup lang="ts" generic="T extends string | number">
import {
    SelectContent,
    SelectItem,
    SelectItemIndicator,
    SelectItemText,
    SelectPortal,
    SelectRoot,
    SelectScrollDownButton,
    SelectScrollUpButton,
    SelectTrigger,
    SelectValue,
    SelectViewport,
} from 'reka-ui'
import { computed } from 'vue'
import type { Size } from '../../options'
import { glyphs } from '../icon/glyphs'
import TwIcon from '../icon/Icon.vue'
import { HEIGHTS, type Option, omit, toOption, useField } from './field'

// Reka's root owns the native select in a form. The trigger takes the rest, including its accessible name.
defineOptions({ inheritAttrs: false })
const FORM = ['name', 'required', 'autocomplete']

/** A face of the current option over a list as wide as it, opened under its start, scrolled to the current option. */
const props = withDefaults(
    defineProps<{
        items: (Option<T> | T)[]
        placeholder?: string
        disabled?: boolean
        /** A glyph before the value whatever is picked (a clock for a duration). */
        icon?: string
        size?: Size
    }>(),
    { size: 'md' },
)

const model = defineModel<T>()

// The trigger draws the current option from `items`: reka learns it only once the closed list has mounted.
const options = computed(() => props.items.map(toOption))
const current = computed(() => options.value.find((option) => option.value === model.value))
const leading = computed(() => props.icon ?? current.value?.icon)
const field = useField()
</script>

<template>
    <SelectRoot
        v-model="model"
        :disabled
        :name="$attrs.name as string | undefined"
        :required="$attrs.required as boolean | undefined"
        :autocomplete="$attrs.autocomplete as string | undefined">
        <SelectTrigger
            :id="field?.id"
            :aria-invalid="field?.invalid.value || undefined"
            :aria-describedby="field?.describedBy.value"
            v-bind="omit($attrs, FORM)"
            class="tw-field type-name flex w-full items-center justify-between gap-2 px-3 text-fg-1 disabled:opacity-50 data-placeholder:text-fg-3"
            :class="HEIGHTS[size]">
            <SelectValue :placeholder class="flex min-w-0 items-center gap-2">
                <TwIcon v-if="leading" :name="leading" class="shrink-0 text-fg-2" />
                <span class="truncate">{{ current?.label ?? placeholder }}</span>
            </SelectValue>
            <TwIcon :name="glyphs.chevronDown" class="tw-select-chevron shrink-0 text-fg-3" />
        </SelectTrigger>

        <SelectPortal>
            <SelectContent
                position="popper"
                side="bottom"
                align="start"
                :side-offset="6"
                :collision-padding="8"
                class="tw-pop tw-float tw-menu layer-float min-w-(--reka-select-trigger-width) rounded-lg">
                <SelectScrollUpButton class="flex shrink-0 justify-center py-1 text-fg-3">
                    <TwIcon :name="glyphs.chevronUp" />
                </SelectScrollUpButton>
                <SelectViewport class="tw-scroll p-u-1">
                    <SelectItem
                        v-for="option in options"
                        :key="option.value"
                        :value="option.value"
                        :disabled="option.disabled"
                        class="type-name touch-row flex min-h-8 items-center gap-2 rounded-md px-2.5 text-fg-1 outline-none data-highlighted:bg-hover data-[state=checked]:bg-accent-soft data-disabled:opacity-50">
                        <TwIcon v-if="option.icon" :name="option.icon" class="shrink-0" />
                        <SelectItemText class="min-w-0 flex-1 truncate">{{ option.label }}</SelectItemText>
                        <SelectItemIndicator class="flex shrink-0 text-accent-ink">
                            <TwIcon :name="glyphs.check" />
                        </SelectItemIndicator>
                    </SelectItem>
                </SelectViewport>
                <SelectScrollDownButton class="flex shrink-0 justify-center py-1 text-fg-3">
                    <TwIcon :name="glyphs.chevronDown" />
                </SelectScrollDownButton>
            </SelectContent>
        </SelectPortal>
    </SelectRoot>
</template>
