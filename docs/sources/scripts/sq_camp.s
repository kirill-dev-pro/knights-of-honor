module sq_camp;

int main(CSquad *self, TSLPoint ptWhere)
{
  long res = 99, hTent;
  TSL3DPoint pt; pt.x = ptWhere.x; pt.y = ptWhere.y; pt.z = 0;
  self->SetEnemy(0);
  self->SetUnitsScript("u_march");
  while (666) {
    res = self->MoveTowardsPt(this, &pt, 0, 500, (long *) 0);
    if (res >= MSR_ARRIVED)
      break;
  }
  if (res != MSR_ARRIVED) return 0;
  
  hTent = CampSquad(self);
  if (!hTent) return 0;
  while (self->m_hTent && !self->NearTent()) {
    self->SetStatusID(SQ_CAMPING);
    res = self->March(this, 1000);
    if (res >= MSR_ARRIVED)
      break;
  }
  
  if (!self->m_hTent) return 0;
  
  if (self->NearTent()) {
    self->SetStatusID(SQ_DEPLOYED);
    this->Sleep(6000);
  }

  return 0;
};
