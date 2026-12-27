import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { TwFormField, TwTextarea } from '@tweak/ui'
import { ref } from 'vue'

const meta = {
    title: 'Form/Textarea',
    component: TwTextarea,
    args: {
        rows: 3,
        maxlength: 120,
        placeholder: 'Write a few lines',
        required: true,
        readonly: false,
        disabled: false,
    },
} satisfies Meta<typeof TwTextarea>

export default meta
type Story = StoryObj<typeof meta>

export const Playground: Story = {
    render: (args) => ({
        components: { TwFormField, TwTextarea },
        setup: () => ({ args, text: ref('') }),
        template: `
            <TwFormField class="max-w-sm" label="Notes" :required="args.required" description="Drag the bottom edge to resize.">
                <TwTextarea v-bind="args" v-model="text" />
            </TwFormField>
        `,
    }),
}

export const States: Story = {
    render: () => ({
        components: { TwFormField, TwTextarea },
        setup: () => ({ text: ref('First line\nSecond line') }),
        template: `
            <div class="flex max-w-sm flex-col gap-u-4">
                <TwFormField label="Summary" required error="Enter a summary.">
                    <TwTextarea required :rows="2" :maxlength="80" placeholder="Up to 80 characters" />
                </TwFormField>
                <TwFormField label="Read-only">
                    <TwTextarea readonly :model-value="text" />
                </TwFormField>
                <TwTextarea id="disabled-notes" aria-label="Disabled notes" disabled :model-value="text" />
            </div>
        `,
    }),
}
