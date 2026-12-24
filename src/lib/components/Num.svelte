<script>
  // A number field. It never stores an invalid number: out of range is clamped, and an empty field goes back to
  // the last value, or to null if `optional`.
  let { value = $bindable(), min = 0, max = Infinity, step = 1, unit = '', optional = false, placeholder = '', label } = $props()

  function read(event) {
    const text = event.currentTarget.value
    if (text === '') {
      if (optional) value = null
    } else {
      const n = Math.min(max, Math.max(min, +text))
      value = Number.isInteger(step) ? Math.round(n) : n
    }
    event.currentTarget.value = value ?? ''
  }
</script>

<label class="input w-full">
  <input type="number" {min} max={max === Infinity ? undefined : max} {step} {placeholder} value={value ?? ''} onchange={read} aria-label={label} />
  {#if unit}<span class="label">{unit}</span>{/if}
</label>
