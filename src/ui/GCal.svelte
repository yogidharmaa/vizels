<script lang="ts">
  // Google Calendar logo (supplied by the owner): marks what comes from Google Calendar.
  import logo from '../assets/google-calendar.png';

  interface Props {
    size?: number;
    /** Light tile behind the logo (for use on the blue / teal buttons). */
    plate?: boolean;
  }
  let { size = 14, plate = false }: Props = $props();
</script>

<img class:plate src={logo} width={size} height={Math.round(size * 1.07)} alt="" draggable="false" />

<style>
  img {
    display: block;
    flex: none;
    object-fit: contain;
  }
  img.plate {
    box-sizing: content-box;
    padding: 1.5px;
    border-radius: 4px;
    background: #fff;
  }
</style>
