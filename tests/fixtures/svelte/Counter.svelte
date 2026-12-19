<!-- <script>function commented() {}</script> -->
<script module lang="ts">
  /** Formats a total. */
  function format(n: number) { return n.toString() }
  export { format }
</script>

<script
  lang="ts" generics="T extends Map<number, string>"
>
  import Badge from './Badge.svelte'
  /** Keeps the count positive. */
  const format = (n: number) => n > 0 ? n : 0
  function count(items: T) {
    return format(items.size)
  }
</script>

<Badge />
<style>
  button::before { content: "<script>function styled() {}</script>" }
</style>
