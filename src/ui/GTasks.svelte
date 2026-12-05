<script lang="ts">
  // Google Tasks logo (supplied by the owner): marks what lives in Google Tasks.
  import logo from '../assets/google-tasks.png';

  interface Props {
    size?: number;
    /** White disc behind the logo (for use on the blue buttons). */
    plate?: boolean;
  }
  let { size = 14, plate = false }: Props = $props();
</script>

<img class:plate src={logo} width={size} height={Math.round(size * 0.95)} alt="" draggable="false" />

<style>
  img {
    display: block;
    flex: none;
    object-fit: contain;
  }
  img.plate {
    box-sizing: content-box;
    padding: 1.5px;
    border-radius: 50%;
    background: #fff;
  }
</style>
