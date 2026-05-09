

deploy-and-run profile wh-id:
    databricks bundle deploy --profile {{profile}} --var "sql_warehouse_id={{wh-id}}"
    databricks bundle run rocket-app-rust --profile {{profile}} --var "sql_warehouse_id={{wh-id}}"

logs profile:
    databricks apps logs rocket-app-rust --profile {{profile}}
