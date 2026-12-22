module a_deploy;

int main(CArmy *pArmy, long h)
{
  long res = 0;
  if (!pArmy) return 0;
  if (!h)
    h = pArmy->GetHome();
  if (!h || !pArmy->CanDeploy(h, FALSE))
    return 0;  
  while (res < MSR_ARRIVED)
    res = pArmy->MoveTowardsH(this, h, pArmy->FightRange(h), 1000, (long *) 0);
  if (res == MSR_ARRIVED)  
  pArmy->Deploy(h);
  return 0;
};
