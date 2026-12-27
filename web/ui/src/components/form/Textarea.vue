<script setup lang="ts">
import { useTemplateRef } from 'vue'
import { useField } from './field'

defineProps<{
    id?: string
    rows?: number | string
    maxlength?: number | string
    placeholder?: string
    required?: boolean
    readonly?: boolean
    disabled?: boolean
}>()

const model = defineModel<string>({ default: '' })
const field = useField()
const textarea = useTemplateRef('textarea')

defineExpose({ focus: () => textarea.value?.focus(), blur: () => textarea.value?.blur() })
</script>

<template>
    <textarea
        ref="textarea"
        :id="field?.id ?? id"
        :aria-invalid="field?.invalid.value || undefined"
        :aria-describedby="field?.describedBy.value"
        v-model="model"
        :rows
        :maxlength
        :placeholder
        :required
        :readonly
        :disabled
        class="tw-field type-field block w-full min-w-0 resize-y bg-transparent px-3 py-u-1.5 text-fg-1 outline-none placeholder:text-fg-3 read-only:text-fg-2 disabled:pointer-events-none disabled:opacity-50" />
</template>
