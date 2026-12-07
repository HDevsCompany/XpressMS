-- 15_ordenes_costo_y_avisos.sql
-- Diagnóstico y costo de cada orden de servicio, y el registro de los avisos por SMS al cliente.
-- Se puede ejecutar más de una vez sin problema (usa "if not exists").
-- Ejecutar DESPUÉS de 14_indicadores_y_atencion.sql.

Alter table ServicioTecnico.Ordenes add column if not exists OrdenesDiagnostico varchar(500);
Alter table ServicioTecnico.Ordenes add column if not exists OrdenesCosto numeric(10,2);

DO $$
BEGIN
	IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ordenescostock') THEN
		Alter table ServicioTecnico.Ordenes
			add constraint OrdenesCostoCK check (OrdenesCosto is null or OrdenesCosto >= 0);
	END IF;
END $$;

-- OrdenesAvisos: cada SMS que el sistema intentó enviar al cliente por un cambio de su orden.
-- Si el envío falla, el cambio de estado igual se guarda; aquí queda constancia para que el personal llame.
Create table if not exists ServicioTecnico.OrdenesAvisos
(
	OrdenesAvisosCodigo char(9),
	OrdenesAvisosOrden char(9) not null,
	OrdenesAvisosEstadoOrden char(3) not null,
	OrdenesAvisosEnviado char(1) not null,
	OrdenesAvisosDetalle varchar(200),
	OrdenesAvisosFecha timestamptz not null Default now(),
	constraint OrdenesAvisosPK primary key (OrdenesAvisosCodigo),
	constraint OrdenesAvisosOrdenesFK foreign key (OrdenesAvisosOrden)
		references ServicioTecnico.Ordenes (OrdenesCodigo),
	constraint OrdenesAvisosEnviadoCK check (OrdenesAvisosEnviado = 'S' or OrdenesAvisosEnviado = 'N')
);
Create index if not exists OrdenesAvisosOrdenIX on ServicioTecnico.OrdenesAvisos (OrdenesAvisosOrden);
