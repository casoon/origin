<script lang="ts">
  import { LicensePanel } from "@casoon/origin-ui";
  import { licenseApi } from "./client";
</script>

<LicensePanel
  api={licenseApi}
  description="Without a valid license this application runs in restricted mode."
  keyPlaceholder="__LICENSE_TOOL__-XXXX-XXXX-XXXX-XXXX"
/>
