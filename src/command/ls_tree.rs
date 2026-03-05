pub(crate) fn invoke(name_only: bool) -> anyhow::Result<()> {
    anyhow::ensure!(name_only, "for now, only --name-only is supported");
    todo!()
}