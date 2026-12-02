<script lang="ts">
  interface Props {
    checked: boolean;
    disabled?: boolean;
    ariaLabel: string;
    onToggle: () => void;
  }

  let { checked, disabled = false, ariaLabel, onToggle }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  {disabled}
  aria-checked={checked}
  aria-label={ariaLabel}
  onclick={onToggle}
  class="win-switch"
  data-checked={checked ? 'true' : 'false'}
>
  <span class="win-switch-thumb"></span>
</button>
